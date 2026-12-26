use anyhow::{Result, bail};
use bitvec_helpers::{bitslice_reader::BitSliceReader, bitstream_io_writer::BitstreamIoWriter};

use super::edit_config::EditCllMetadata;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CllMetadata {
    pub max_content_light_level: u16,
    pub max_frame_average_light_level: u16,
}

impl CllMetadata {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut reader = BitSliceReader::new(data);

        Ok(Self {
            max_content_light_level: reader.get_n(16)?,
            max_frame_average_light_level: reader.get_n(16)?,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut writer = BitstreamIoWriter::with_capacity(4);

        writer.write::<16, u16>(self.max_content_light_level)?;
        writer.write::<16, u16>(self.max_frame_average_light_level)?;

        Ok(writer.into_inner())
    }

    /// Full metadata from the config, used when the stream doesn't have any
    pub fn from_config(src: &EditCllMetadata) -> Result<Self> {
        let Some(max_content_light_level) = src.max_content_light_level else {
            bail!(
                "CLL metadata is missing from the stream, the config must provide max_content_light_level"
            );
        };

        let Some(max_frame_average_light_level) = src.max_frame_average_light_level else {
            bail!(
                "CLL metadata is missing from the stream, the config must provide max_frame_average_light_level"
            );
        };

        Ok(Self {
            max_content_light_level,
            max_frame_average_light_level,
        })
    }

    pub fn copy(mut self, src: &EditCllMetadata) -> Self {
        if let Some(max_cll) = src.max_content_light_level {
            self.max_content_light_level = max_cll;
        }

        if let Some(max_fall) = src.max_frame_average_light_level {
            self.max_frame_average_light_level = max_fall;
        }

        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_config() -> Result<()> {
        let config = EditCllMetadata {
            max_content_light_level: Some(1000),
            max_frame_average_light_level: Some(400),
        };

        assert_eq!(
            CllMetadata::from_config(&config)?,
            CllMetadata {
                max_content_light_level: 1000,
                max_frame_average_light_level: 400,
            }
        );

        Ok(())
    }

    #[test]
    fn test_from_config_incomplete() {
        let config = EditCllMetadata {
            max_content_light_level: Some(1000),
            max_frame_average_light_level: None,
        };

        assert!(CllMetadata::from_config(&config).is_err());
    }
}
