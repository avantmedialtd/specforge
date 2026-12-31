//! The licence notices of the third-party code SpecForge contains
//! (`product-identity`: *Third-Party Notices Ship With Every Download*).
//!
//! `scripts/third-party-notices.ts` writes the file and CI holds it to the
//! lock files. The graphical frontends show the same file from their bundle;
//! this is how the two command-line binaries carry it.

use std::io::{self, ErrorKind, Write};

const THIRD_PARTY: &str = include_str!("../../../src/assets/licences/THIRD-PARTY.txt");

/// Write the notices to `out`. A reader that stops early (`--licences | head`)
/// is not an error.
pub fn write_notices(out: &mut dyn Write) -> io::Result<()> {
    match out
        .write_all(THIRD_PARTY.as_bytes())
        .and_then(|()| out.flush())
    {
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Failing(ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_whole_text_is_written() {
        let mut out = Vec::new();
        write_notices(&mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("THIRD-PARTY NOTICES\n"));
        assert_eq!(text, THIRD_PARTY);
    }

    #[test]
    fn a_reader_that_stops_early_is_not_an_error() {
        assert!(write_notices(&mut Failing(ErrorKind::BrokenPipe)).is_ok());
    }

    #[test]
    fn any_other_failure_is_reported() {
        let failed = write_notices(&mut Failing(ErrorKind::StorageFull)).unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::StorageFull);
    }
}
