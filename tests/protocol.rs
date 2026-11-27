mod support;
use anyhow::Result;
use dueprologic::{board, flash::*, transport::Transport};
use std::time::Duration;
use support::Model;

#[test]
fn identifies_and_reloads_without_touching_channel_b() -> Result<()> {
    let mut dev = Model::new();
    board::with_flash(&mut dev, |_, id| {
        assert_eq!(id, JEDEC);
        Ok(())
    })?;
    assert_eq!(dev.commands, vec![vec![0x9f, 0, 0, 0]; 3]);
    assert!(dev.modes.iter().all(|m| m & (MISO | DONE | 16) == 0));
    assert_eq!(dev.modes.last(), Some(&0));
    Ok(())
}
#[test]
fn reads_across_usb_blocks_at_nonzero_address() -> Result<()> {
    let mut dev = Model::new();
    let expected = dev.memory[17..1048].to_vec();
    board::with_flash(&mut dev, |f, _| {
        assert_eq!(f.read(17, 1031, |_, _| Ok(()))?, expected);
        Ok(())
    })?;
    assert_eq!(&dev.commands.last().unwrap()[..4], &[3, 0, 0, 17]);
    Ok(())
}
#[test]
fn page_is_one_spi_transaction_despite_usb_fragmentation() -> Result<()> {
    let mut dev = Model::new();
    let bytes: Vec<u8> = (0..=255).collect();
    board::with_flash(&mut dev, |f, _| {
        f.erase_sector(0)?;
        f.program_page(256, &bytes)?;
        assert_eq!(f.read(256, 256, |_, _| Ok(()))?, bytes);
        f.disable_write()
    })?;
    let pages: Vec<_> = dev.commands.iter().filter(|c| c[0] == 2).collect();
    assert_eq!(pages.len(), 1);
    assert_eq!(&pages[0][4..], &bytes);
    Ok(())
}
#[test]
fn refuses_spi_if_reset_is_not_observed() {
    let mut dev = Model::new();
    dev.stuck_done = true;
    assert!(
        board::with_flash(&mut dev, |_, _| Ok(()))
            .unwrap_err()
            .to_string()
            .contains("CONF_DONE")
    );
    assert!(dev.commands.is_empty());
}
#[test]
fn rejects_bounds_before_any_write() -> Result<()> {
    let mut dev = Model::new();
    dev.mode(OUTPUTS)?;
    let mut f = Flash {
        transport: &mut dev,
    };
    assert!(f.erase_sector(1).is_err());
    assert!(f.erase_sector(SIZE).is_err());
    assert!(f.program_page(255, &[1, 2]).is_err());
    assert!(f.program_page(SIZE, &[1]).is_err());
    assert!(f.read(usize::MAX, 2, |_, _| Ok(())).is_err());
    assert!(f.read(0, 0, |_, _| Ok(())).is_err());
    assert!(dev.commands.is_empty());
    Ok(())
}
#[test]
fn protection_prevents_write_enable() -> Result<()> {
    let mut dev = Model::new();
    dev.sr = 4;
    board::with_flash(&mut dev, |f, _| {
        assert!(f.erase_sector(0).is_err());
        assert_eq!(f.status()?, 4);
        Ok(())
    })?;
    assert!(dev.commands.iter().all(|c| c[0] != 6));
    Ok(())
}
#[test]
fn busy_timeout_and_verification_mismatch_are_errors() -> Result<()> {
    let mut dev = Model::new();
    dev.mode(OUTPUTS)?;
    dev.sr = 1;
    assert!(
        Flash {
            transport: &mut dev
        }
        .wait_ready(Duration::ZERO)
        .is_err()
    );
    assert!(compare(&[1, 2], &[1, 3]).is_err());
    assert!(compare(&[1], &[1, 2]).is_err());
    Ok(())
}
#[test]
fn preserves_original_error_when_cleanup_also_fails() {
    let mut dev = Model::new();
    dev.fail_spi = true;
    dev.fail_cleanup = true;
    let error = board::with_flash(&mut dev, |_, _| Ok(()))
        .unwrap_err()
        .to_string();
    assert!(error.contains("USB simulado perdido"), "{error}");
    assert!(error.contains("limpieza simulada fallida"), "{error}");
}
#[test]
fn different_sectors_only_and_wrong_sizes_rejected() -> Result<()> {
    let original = vec![255; SIZE];
    let mut new = original.clone();
    new[SECTOR + 7] = 1;
    assert_eq!(changed_sectors(&original, &new)?, vec![SECTOR]);
    assert!(changed_sectors(&original[..20], &new).is_err());
    Ok(())
}

#[test]
fn interruption_during_continuous_read_releases_bus() -> Result<()> {
    let mut dev = Model::new();
    let before = dev.memory.clone();
    let result = board::with_flash(&mut dev, |f, _| {
        f.read(0, 1031, |done, _| {
            anyhow::ensure!(done < 20, "interrupcion simulada");
            Ok(())
        })
    });
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("interrupcion simulada")
    );
    assert_eq!(dev.modes.last(), Some(&0));
    assert_eq!(dev.memory, before);
    Ok(())
}

#[test]
fn larger_read_blocks_preserve_alignment_partial_tail_and_exchange_counts() -> Result<()> {
    let mut dev = Model::new();
    let expected = dev.memory[1234..9431].to_vec();
    board::with_flash(&mut dev, |f, _| {
        for bytes in [1, 10, 20, 40, 80, 128, 160, 256, 512, 1024, 2048, 4096] {
            let before = f.transport.exchange_calls;
            assert_eq!(
                f.read_with_block(1234, 8197, ReadBlock::new(bytes)?, |_, _| Ok(()))?,
                expected
            );
            assert_eq!(
                f.transport.exchange_calls - before,
                8197_usize.div_ceil(bytes) + 2
            );
        }
        Ok(())
    })?;
    assert_eq!(dev.max_states, 4096 * 24);
    assert!(dev.commands.iter().all(|c| matches!(c[0], 0x9f | 3)));
    Ok(())
}

#[test]
fn invalid_read_block_sizes_are_rejected() {
    assert!(ReadBlock::new(0).is_err());
    assert!(ReadBlock::new(4097).is_err());
    assert!(ReadBlock::new(usize::MAX).is_err());
    assert_eq!(ReadBlock::DEFAULT.bytes(), 10);
}

#[test]
fn transport_selects_overlap_before_crossing_fifo_capacity() -> Result<()> {
    use dueprologic::transport::{
        ExchangeStrategy, MAX_EXCHANGE_STATES, MAX_SYNC_STATES, strategy,
    };
    assert_eq!(strategy(MAX_SYNC_STATES)?, ExchangeStrategy::Sequential);
    assert_eq!(strategy(MAX_SYNC_STATES + 1)?, ExchangeStrategy::Overlapped);
    assert_eq!(strategy(4096 * 24)?, ExchangeStrategy::Overlapped);
    assert!(strategy(0).is_err());
    assert!(strategy(MAX_EXCHANGE_STATES + 1).is_err());
    Ok(())
}
