use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use anyhow::Result;
use hevc_parser::utils::clear_start_code_emulation_prevention_3_byte;
use indicatif::ProgressBar;

use hevc_parser::HevcParser;
use hevc_parser::hevc::{
    NAL_BLA_N_LP, NAL_BLA_W_LP, NAL_BLA_W_RADL, NAL_CRA_NUT, NAL_IDR_N_LP, NAL_IDR_W_RADL,
    NAL_SEI_PREFIX, NALUnit, SeiMessage,
};
use hevc_parser::io::processor::{HevcProcessor, HevcProcessorOpts};
use hevc_parser::io::{IoFormat, IoProcessor, StartCodePreset};
use num_enum::TryFromPrimitive;

use crate::utils::encode_payload_to_sei_prefix;

use super::cll_metadata::CllMetadata;
use super::mdcv_metadata::MdcvMetadata;
use super::utils::sei_message_data;
use super::{Opt, edit_config::EditConfig};

pub struct Processor {
    input: PathBuf,
    config: EditConfig,

    progress_bar: ProgressBar,
    writer: BufWriter<File>,

    /// Add the metadata once, before the first picture, and remove the other occurrences
    single_insert: bool,

    /// SEI payload types already present in the current GOP
    gop_has_mdcv: bool,
    gop_has_cll: bool,
    /// The metadata was already written to the output, only relevant with `single_insert`
    mdcv_placed: bool,
    cll_placed: bool,
    /// The first picture of the stream was processed
    first_picture: bool,
}

/// IRAP pictures start a new GOP, and are preceded by the SEI of that GOP
const fn is_irap(nal_type: u8) -> bool {
    matches!(
        nal_type,
        NAL_BLA_W_LP | NAL_BLA_W_RADL | NAL_BLA_N_LP | NAL_IDR_W_RADL | NAL_IDR_N_LP | NAL_CRA_NUT
    )
}

#[derive(TryFromPrimitive, Debug, Clone, PartialEq, Eq)]
#[repr(u8)]
enum SeiPayloadType {
    MasteringDisplayColourVolume = 137,
    ContentLightLevel = 144,
}

pub enum EditedSei<'a> {
    None(&'a SeiMessage),
    Mdcv((&'a SeiMessage, MdcvMetadata)),
    Cll((&'a SeiMessage, CllMetadata)),
}

impl Processor {
    pub fn execute(opt: Opt) -> Result<()> {
        let mut config = EditConfig::from_path(&opt.config)?;
        config.setup()?;

        let Opt {
            input,
            input_pos,
            output,
            single_insert,
            ..
        } = opt;

        let input = crate::utils::input_from_either(input, input_pos)?;

        let format = hevc_parser::io::format_from_path(&input)?;

        let hevc_out = match output {
            Some(path) => path,
            None => PathBuf::from("hdr_edited_output.hevc"),
        };

        let pb = crate::utils::initialize_progress_bar(&format, &input)?;

        let mut processor = Self {
            input,
            config,
            progress_bar: pb,
            writer: BufWriter::with_capacity(
                100_000,
                File::create(&hevc_out).expect("Can't create file"),
            ),
            single_insert,
            gop_has_mdcv: false,
            gop_has_cll: false,
            mdcv_placed: false,
            cll_placed: false,
            first_picture: false,
        };

        processor.process_input(&format)
    }

    pub fn process_input(&mut self, format: &IoFormat) -> Result<()> {
        let chunk_size = 100_000;

        let processor_opts = HevcProcessorOpts {
            parse_nals: false,
            ..Default::default()
        };
        let mut processor = HevcProcessor::new(format.clone(), processor_opts, chunk_size);

        let file_path = if let IoFormat::RawStdin = format {
            None
        } else {
            Some(self.input.clone())
        };

        processor.process_file(self, file_path)
    }

    /// Writes SEI NAL units for the metadata the config asks for and the GOP doesn't have
    fn insert_missing_metadata(&mut self) -> Result<()> {
        // With --single-insert, only the first picture gets the metadata
        if !self.gop_has_mdcv
            && (!self.single_insert || !self.mdcv_placed)
            && let Some(mdcv) = &self.config.mdcv
        {
            let payload = MdcvMetadata::from_config(mdcv)?.encode()?;
            let nal_data = encode_payload_to_sei_prefix(
                SeiPayloadType::MasteringDisplayColourVolume as u8,
                &payload,
            )?;

            NALUnit::write_with_preset(
                &mut self.writer,
                &nal_data,
                StartCodePreset::Four,
                NAL_SEI_PREFIX,
                false,
            )?;

            self.mdcv_placed = true;
        }

        if !self.gop_has_cll
            && (!self.single_insert || !self.cll_placed)
            && let Some(cll) = &self.config.cll
        {
            let payload = CllMetadata::from_config(cll)?.encode()?;
            let nal_data =
                encode_payload_to_sei_prefix(SeiPayloadType::ContentLightLevel as u8, &payload)?;

            NALUnit::write_with_preset(
                &mut self.writer,
                &nal_data,
                StartCodePreset::Four,
                NAL_SEI_PREFIX,
                false,
            )?;

            self.cll_placed = true;
        }

        Ok(())
    }

    fn get_edited_sei_for_message<'a>(
        sei_payload: &[u8],
        msg: &'a SeiMessage,
        config: &EditConfig,
    ) -> Result<EditedSei<'a>> {
        // leave original sei untouched by default
        let mut ret = Ok(EditedSei::None(msg));

        let payload_type = SeiPayloadType::try_from(msg.payload_type).ok();
        if payload_type.is_none() {
            return ret;
        }

        let payload_type = payload_type.unwrap();
        let data = sei_message_data(msg, sei_payload);

        match payload_type {
            SeiPayloadType::MasteringDisplayColourVolume => {
                if let Some(new_mdcv) = config.mdcv.as_ref() {
                    ret = MdcvMetadata::parse(data)
                        .map(|meta| EditedSei::Mdcv((msg, meta.copy(new_mdcv))));
                }
            }
            SeiPayloadType::ContentLightLevel => {
                if let Some(new_cll) = config.cll.as_ref() {
                    ret = CllMetadata::parse(data)
                        .map(|meta| EditedSei::Cll((msg, meta.copy(new_cll))));
                }
            }
        };

        ret
    }
}

impl IoProcessor for Processor {
    fn input(&self) -> &std::path::PathBuf {
        &self.input
    }

    fn update_progress(&mut self, delta: u64) {
        self.progress_bar.inc(delta);
    }

    fn process_nals(&mut self, _parser: &HevcParser, nals: &[NALUnit], chunk: &[u8]) -> Result<()> {
        for nal in nals {
            let nal_data = &chunk[nal.start..nal.end];

            if nal.nal_type == NAL_SEI_PREFIX {
                let sei_payload = clear_start_code_emulation_prevention_3_byte(nal_data);
                let messages = SeiMessage::parse_sei_rbsp(&sei_payload)?;

                // With --single-insert, every occurrence after the first one is removed
                let mut kept: Vec<&SeiMessage> = Vec::with_capacity(messages.len());

                for msg in &messages {
                    match SeiPayloadType::try_from(msg.payload_type) {
                        Ok(SeiPayloadType::MasteringDisplayColourVolume)
                            if self.config.mdcv.is_some() =>
                        {
                            if self.single_insert && self.mdcv_placed {
                                continue;
                            }

                            self.mdcv_placed = true;
                            self.gop_has_mdcv = true;
                        }
                        Ok(SeiPayloadType::ContentLightLevel) if self.config.cll.is_some() => {
                            if self.single_insert && self.cll_placed {
                                continue;
                            }

                            self.cll_placed = true;
                            self.gop_has_cll = true;
                        }
                        _ => {}
                    }

                    kept.push(msg);
                }

                if kept.is_empty() {
                    // The NAL only held metadata that was already written
                    continue;
                }

                if !kept
                    .iter()
                    .any(|e| SeiPayloadType::try_from(e.payload_type).is_ok())
                {
                    // No message that can be edited, rewrite NAL
                    NALUnit::write_with_preset(
                        &mut self.writer,
                        nal_data,
                        StartCodePreset::Four,
                        nal.nal_type,
                        false,
                    )?;

                    continue;
                }

                let mut edited_seis = kept
                    .iter()
                    .map(|msg| Self::get_edited_sei_for_message(&sei_payload, msg, &self.config));

                if kept.len() > 1 {
                    let mut new_nals = Vec::with_capacity(kept.len());

                    // Split all messages into separate NALs, even if they're not edited
                    for edited_res in edited_seis {
                        let edited_sei = edited_res?;
                        new_nals.push(edited_sei.encode_to_nal(&sei_payload)?);
                    }

                    for data in new_nals {
                        NALUnit::write_with_preset(
                            &mut self.writer,
                            &data,
                            StartCodePreset::Four,
                            nal.nal_type,
                            false,
                        )?;
                    }
                } else if let Some(edited_res) = edited_seis.next_back() {
                    let final_data = edited_res?.encode_to_nal(&sei_payload)?;

                    NALUnit::write_with_preset(
                        &mut self.writer,
                        &final_data,
                        StartCodePreset::Four,
                        nal.nal_type,
                        false,
                    )?;
                }
            } else if NALUnit::is_type_slice(nal.nal_type) {
                if is_irap(nal.nal_type) || !self.first_picture {
                    // Add the metadata at the start of every GOP missing it,
                    // or only before the first picture with --single-insert
                    self.insert_missing_metadata()?;

                    if is_irap(nal.nal_type) {
                        self.gop_has_mdcv = false;
                        self.gop_has_cll = false;
                    }
                }

                self.first_picture = true;

                NALUnit::write_with_preset(
                    &mut self.writer,
                    nal_data,
                    StartCodePreset::Four,
                    nal.nal_type,
                    false,
                )?;
            } else {
                NALUnit::write_with_preset(
                    &mut self.writer,
                    nal_data,
                    StartCodePreset::Four,
                    nal.nal_type,
                    false,
                )?;
            }
        }

        Ok(())
    }

    fn finalize(&mut self, _parser: &HevcParser) -> Result<()> {
        self.progress_bar.finish_and_clear();
        self.writer.flush()?;

        Ok(())
    }
}

impl EditedSei<'_> {
    pub const fn payload_type(&self) -> u8 {
        match self {
            Self::Mdcv(_) => SeiPayloadType::MasteringDisplayColourVolume as u8,
            Self::Cll(_) => SeiPayloadType::ContentLightLevel as u8,
            _ => unreachable!(),
        }
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>> {
        match self {
            Self::Mdcv((_, meta)) => meta.encode(),
            Self::Cll((_, meta)) => meta.encode(),
            _ => unreachable!(),
        }
    }

    pub fn encode_to_nal(&self, sei_payload: &[u8]) -> Result<Vec<u8>> {
        match self {
            Self::None(msg) => {
                encode_payload_to_sei_prefix(msg.payload_type, sei_message_data(msg, sei_payload))
            }
            _ => encode_payload_to_sei_prefix(self.payload_type(), &self.encode_payload()?),
        }
    }
}
