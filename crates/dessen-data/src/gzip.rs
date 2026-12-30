//! Forward-only streaming gzip (RFC 1952 single-member) decompression.
//!
//! No whole decompressed feed is allocated: compressed bytes come from any
//! [`ChunkSource`] through a 4 KiB input buffer, and raw DEFLATE is inflated
//! on demand straight into the caller's output buffer with `miniz_oxide`'s
//! boxed streaming [`InflateState`]. The gzip header is parsed here (including
//! the optional FEXTRA/FNAME/FCOMMENT/FHCRC fields) and the 8-byte trailer
//! (CRC32 + ISIZE) is skipped, not validated. Concatenated multi-member gzip
//! streams are not supported.

use alloc::boxed::Box;

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};

const INPUT_CAP: usize = 4096;
const TRAILER_LEN: usize = 8;

const FHCRC: u8 = 0x02;
const FEXTRA: u8 = 0x04;
const FNAME: u8 = 0x08;
const FCOMMENT: u8 = 0x10;
const RESERVED_FLAGS: u8 = 0xE0;

/// A forward-only byte source for compressed input (for example a card file
/// read sequentially). Returns up to `out.len()` bytes, 0 at end of input, or
/// [`GzipError::Io`] when the underlying storage cannot be read.
pub trait ChunkSource {
    fn read(&mut self, out: &mut [u8]) -> Result<usize, GzipError>;
}

impl ChunkSource for &[u8] {
    fn read(&mut self, out: &mut [u8]) -> Result<usize, GzipError> {
        let count = out.len().min(self.len());
        out[..count].copy_from_slice(&self[..count]);
        *self = &self[count..];
        Ok(count)
    }
}

/// Errors from gzip parsing/decompression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GzipError {
    /// The compressed source could not be read.
    Io,
    /// Invalid header, bad flags/method, or corrupt DEFLATE data.
    Malformed,
    /// Input ended before the header, DEFLATE stream or 8-byte trailer.
    Truncated,
}

/// Whether `bytes` starts with the two-byte gzip magic (`1f 8b`).
pub fn is_gzip_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 2 && bytes[0] == 0x1F && bytes[1] == 0x8B
}

/// Streaming single-member gzip reader over a forward-only chunk source.
pub struct GzipReader<R: ChunkSource> {
    source: R,
    inflate: Box<InflateState>,
    input: Box<[u8; INPUT_CAP]>,
    pos: usize,
    len: usize,
    eof: bool,
    done: bool,
}

impl<R: ChunkSource> GzipReader<R> {
    /// Creates a reader and parses the gzip header (no DEFLATE data is
    /// inflated yet).
    pub fn new(source: R) -> Result<Self, GzipError> {
        let mut reader = GzipReader {
            source,
            inflate: InflateState::new_boxed(DataFormat::Raw),
            input: Box::new([0u8; INPUT_CAP]),
            pos: 0,
            len: 0,
            eof: false,
            done: false,
        };
        reader.parse_header()?;
        Ok(reader)
    }

    /// Refills the compressed input buffer; returns bytes now buffered.
    fn refill(&mut self) -> Result<usize, GzipError> {
        if self.pos < self.len {
            return Ok(self.len - self.pos);
        }
        if self.eof {
            return Ok(0);
        }
        let count = self.source.read(&mut self.input[..])?;
        if count == 0 {
            self.eof = true;
            self.pos = 0;
            self.len = 0;
            return Ok(0);
        }
        self.pos = 0;
        self.len = count.min(self.input.len());
        Ok(self.len)
    }

    fn read_byte(&mut self) -> Result<u8, GzipError> {
        if self.pos == self.len && self.refill()? == 0 {
            return Err(GzipError::Truncated);
        }
        let byte = self.input[self.pos];
        self.pos += 1;
        Ok(byte)
    }

    fn skip_exact(&mut self, mut count: usize) -> Result<(), GzipError> {
        while count > 0 {
            if self.pos < self.len {
                let take = (self.len - self.pos).min(count);
                self.pos += take;
                count -= take;
            } else if self.refill()? == 0 {
                return Err(GzipError::Truncated);
            }
        }
        Ok(())
    }

    fn skip_cstring(&mut self) -> Result<(), GzipError> {
        while self.read_byte()? != 0 {}
        Ok(())
    }

    fn parse_header(&mut self) -> Result<(), GzipError> {
        if self.read_byte()? != 0x1F || self.read_byte()? != 0x8B {
            return Err(GzipError::Malformed);
        }
        if self.read_byte()? != 8 {
            return Err(GzipError::Malformed);
        }
        let flags = self.read_byte()?;
        if flags & RESERVED_FLAGS != 0 {
            return Err(GzipError::Malformed);
        }
        // MTIME (4), XFL, OS.
        self.skip_exact(6)?;
        if flags & FEXTRA != 0 {
            let len = u16::from_le_bytes([self.read_byte()?, self.read_byte()?]);
            self.skip_exact(usize::from(len))?;
        }
        if flags & FNAME != 0 {
            self.skip_cstring()?;
        }
        if flags & FCOMMENT != 0 {
            self.skip_cstring()?;
        }
        if flags & FHCRC != 0 {
            // Header CRC16 is skipped, not checked.
            self.skip_exact(2)?;
        }
        Ok(())
    }

    fn skip_trailer(&mut self) -> Result<(), GzipError> {
        // CRC32 + ISIZE are skipped, not validated.
        self.skip_exact(TRAILER_LEN)
    }

    /// Decompresses up to `out.len()` bytes into `out`. Returns the number of
    /// bytes written, `0` at the end of the stream, or an error for corrupt or
    /// truncated input. Calls after the end keep returning `Ok(0)`.
    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, GzipError> {
        if self.done || out.is_empty() {
            return Ok(0);
        }
        let mut written = 0usize;
        while written < out.len() {
            if self.pos == self.len && self.refill()? == 0 {
                // Let inflate flush any pending internal output (or report
                // truncation) with an empty input.
            }
            let input_empty = self.pos == self.len;
            let result = {
                let input = &self.input[self.pos..self.len];
                inflate(&mut self.inflate, input, &mut out[written..], MZFlush::None)
            };
            self.pos += result.bytes_consumed.min(self.len - self.pos);
            written += result.bytes_written;
            match result.status {
                Ok(MZStatus::StreamEnd) => {
                    self.skip_trailer()?;
                    self.done = true;
                    return Ok(written);
                }
                Ok(MZStatus::Ok) => {
                    if written == out.len() {
                        return Ok(written);
                    }
                    if result.bytes_consumed == 0 && result.bytes_written == 0 {
                        if input_empty {
                            if self.eof {
                                return Err(GzipError::Truncated);
                            }
                        } else {
                            return Err(GzipError::Malformed);
                        }
                    }
                }
                Ok(_) => return Err(GzipError::Malformed),
                Err(miniz_oxide::MZError::Buf) => {
                    return Err(if input_empty && self.eof {
                        GzipError::Truncated
                    } else {
                        GzipError::Malformed
                    });
                }
                Err(_) => return Err(GzipError::Malformed),
            }
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    const PLAIN: &[u8] = include_bytes!("../tests/fixtures/gzip/plain.json");
    const PLAIN_GZ: &[u8] = include_bytes!("../tests/fixtures/gzip/plain.json.gz");
    const FIELDS_GZ: &[u8] = include_bytes!("../tests/fixtures/gzip/fields.json.gz");

    struct Chunked<'a> {
        bytes: &'a [u8],
        chunk: usize,
    }

    impl ChunkSource for Chunked<'_> {
        fn read(&mut self, out: &mut [u8]) -> Result<usize, GzipError> {
            let count = out.len().min(self.chunk).min(self.bytes.len());
            out[..count].copy_from_slice(&self.bytes[..count]);
            self.bytes = &self.bytes[count..];
            Ok(count)
        }
    }

    fn read_all(bytes: &[u8], chunk: usize, out_chunk: usize) -> Result<Vec<u8>, GzipError> {
        let mut reader = GzipReader::new(Chunked { bytes, chunk })?;
        let mut out = Vec::new();
        let mut buf = alloc::vec![0u8; out_chunk];
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        assert_eq!(reader.read(&mut buf)?, 0);
        Ok(out)
    }

    fn corrupt_deflate_byte(bytes: &[u8]) -> Vec<u8> {
        let mut bad = bytes.to_vec();
        // First raw DEFLATE byte: BFINAL=0, BTYPE=3 (reserved/invalid).
        bad[10] = 0x06;
        bad
    }

    #[test]
    fn magic_and_plain_json() {
        assert!(is_gzip_magic(PLAIN_GZ));
        assert!(!is_gzip_magic(PLAIN));
        assert!(!is_gzip_magic(&[0x1F]));
        assert!(!is_gzip_magic(&[]));
        assert_eq!(read_all(PLAIN_GZ, 4096, 4096).unwrap(), PLAIN);
    }

    #[test]
    fn header_fextra_fname_fcomment_fhcrc() {
        assert_eq!(read_all(FIELDS_GZ, 1, 1).unwrap(), PLAIN);
        assert_eq!(read_all(FIELDS_GZ, 7, 64).unwrap(), PLAIN);
    }

    #[test]
    fn tiny_input_and_output_boundaries() {
        assert_eq!(read_all(PLAIN_GZ, 1, 1).unwrap(), PLAIN);
        assert_eq!(read_all(PLAIN_GZ, 7, 13).unwrap(), PLAIN);
        assert_eq!(read_all(PLAIN_GZ, 7, 4096).unwrap(), PLAIN);
    }

    #[test]
    fn rejects_bad_header_fields() {
        let mut bad_method = PLAIN_GZ.to_vec();
        bad_method[2] = 7;
        assert_eq!(
            GzipReader::new(Chunked {
                bytes: &bad_method,
                chunk: 4096
            })
            .err(),
            Some(GzipError::Malformed)
        );
        let mut reserved = PLAIN_GZ.to_vec();
        reserved[3] |= 0x20;
        assert_eq!(
            GzipReader::new(Chunked {
                bytes: &reserved,
                chunk: 4096
            })
            .err(),
            Some(GzipError::Malformed)
        );
        let mut magic = PLAIN_GZ.to_vec();
        magic[1] = 0;
        assert_eq!(
            GzipReader::new(Chunked {
                bytes: &magic,
                chunk: 4096
            })
            .err(),
            Some(GzipError::Malformed)
        );
    }

    #[test]
    fn truncated_stream_or_trailer_is_an_error() {
        let header_cut = &PLAIN_GZ[..7];
        assert_eq!(
            GzipReader::new(Chunked {
                bytes: header_cut,
                chunk: 7
            })
            .err(),
            Some(GzipError::Truncated)
        );
        let body_cut = &PLAIN_GZ[..PLAIN_GZ.len() - 20];
        assert_eq!(read_all(body_cut, 7, 4096), Err(GzipError::Truncated));
        let trailer_cut = &PLAIN_GZ[..PLAIN_GZ.len() - 3];
        assert_eq!(read_all(trailer_cut, 4096, 4096), Err(GzipError::Truncated));
    }

    #[test]
    fn corrupt_deflate_stream_is_an_error() {
        let bad = corrupt_deflate_byte(PLAIN_GZ);
        assert!(read_all(&bad, 4096, 4096).is_err());
        let mut out = [0u8; 64];
        let mut reader = GzipReader::new(Chunked {
            bytes: &bad,
            chunk: 7,
        })
        .unwrap();
        let mut failed = false;
        loop {
            match reader.read(&mut out) {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => {
                    failed = true;
                    break;
                }
            }
        }
        assert!(failed);
    }
}
