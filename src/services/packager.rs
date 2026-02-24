use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use tar::{Archive, Builder};

pub struct PluginPackager;

impl PluginPackager {
    pub fn new() -> Self {
        Self
    }

    pub fn unpack(&self, archive_path: &Path, dest_dir: &Path) -> Result<()> {
        let file = File::open(archive_path)
            .with_context(|| format!("No se pudo abrir el archivo tar.gz: {:?}", archive_path))?;

        self.unpack_from_reader(file, dest_dir)?;

        Ok(())
    }

    pub fn unpack_from_reader<R: Read>(&self, reader: R, dest_dir: &Path) -> Result<()> {
        let tar = GzDecoder::new(reader);
        let mut archive = Archive::new(tar);

        for entry in archive.entries()? {
            let mut entry = entry.context("Error leyendo entrada del tar")?;

            entry.unpack_in(dest_dir).context("Error extrayendo archivo")?;
        }

        Ok(())
    }

    pub fn generate_checksum(file_path: &Path) -> Result<String> {
        let mut file = File::open(file_path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0; 8192];

        loop {
            let bytes_read = file.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        Ok(hex::encode(hasher.finalize()))
    }

    pub fn convert_zip_to_tar_gz<R: Read + std::io::Seek, W: Write>(
        &self,
        zip_reader: R,
        tar_gz_writer: W,
    ) -> Result<i32> {
        let mut zip = zip::ZipArchive::new(zip_reader).context("Failed to open ZIP archive")?;
        let enc = GzEncoder::new(tar_gz_writer, Compression::default());
        let mut tar = Builder::new(enc);
        let mut file_count = 0;

        for i in 0..zip.len() {
            let mut file = zip.by_index(i).context("Failed to read ZIP entry")?;
            let name = file.name().to_owned();

            if file.is_dir() {
                continue;
            }

            let mut buffer = Vec::new();
            file.read_to_end(&mut buffer).context("Failed to read ZIP entry content")?;

            let mut header = tar::Header::new_gnu();
            header.set_size(buffer.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();

            tar.append_data(&mut header, &name, &buffer[..]).context("Failed to append file to TAR archive")?;
            file_count += 1;
        }

        let mut enc = tar.into_inner().context("Failed to finish TAR archive")?;
        enc.try_finish().context("Failed to finish GZ compression")?;

        Ok(file_count)
    }
}
