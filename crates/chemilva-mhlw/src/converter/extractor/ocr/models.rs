//! The recognition models, downloaded once into the user's cache directory.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

const MANIFEST: &str = include_str!("models.toml");

const HOST: &str = "https://huggingface.co/PaddlePaddle";

const MAX_WAIT_SECONDS: u64 = 60;

/// One directory of the manifest. The character list is a part of
/// `inference.yml` in the published model.
struct Model {
    name: &'static str,
    revision: &'static str,
    model_sha256: &'static str,
    dict_sha256: Option<&'static str>,
}

const MODELS: [Model; 3] = [
    Model {
        name: "PP-OCRv6_small_det_onnx",
        revision: "28fe5895c24fd108c19eb3e8479f4ab385fbfc62",
        model_sha256: "d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e",
        dict_sha256: None,
    },
    Model {
        name: "PP-OCRv6_small_rec_onnx",
        revision: "b8f84f0b80c529de40b4fbb3544b84fa7233a513",
        model_sha256: "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634",
        dict_sha256: Some("b5f2bfe2bdd9448429e3e82b51c789775d9b42f2403d082b00662eb77e401c5d"),
    },
    Model {
        name: "korean_PP-OCRv5_mobile_rec_onnx",
        revision: "5c6f574b8e2230adf4287b33e736d71b9fabd28e",
        model_sha256: "92f0b7785e64fc9090106a241cf4c1eb97472824558272751b88a2a4476d3a08",
        dict_sha256: Some("a88071c68c01707489baa79ebe0405b7beb5cca229f4fc94cc3ef992328802d7"),
    },
];

/// Path of the manifest, after fetching the files that are not there yet.
/// Blocks, so it needs a thread of `spawn_blocking`.
pub(super) fn manifest() -> Result<PathBuf, String> {
    let dir = model_dir().ok_or("no cache directory for the OCR models")?;
    let runtime = tokio::runtime::Handle::try_current().map_err(|e| e.to_string())?;
    runtime
        .block_on(fetch(&dir, HOST))
        .map_err(|e| format!("OCR models: {e}"))
}

/// One file of the downloaded OCR models.
#[derive(Debug, Clone)]
pub struct OcrModelFile {
    pub path: PathBuf,
    /// Published revision of the model the file comes from.
    pub revision: &'static str,
    pub sha256: &'static str,
    pub state: OcrModelState,
}

/// What is at the place of a model file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrModelState {
    Ready,
    Missing,
    /// A file is there with another content.
    Different,
}

/// The directory of the downloaded models, and each file in it with its state.
/// Nothing is downloaded. `None` where there is no cache directory.
pub fn ocr_model_files() -> Option<(PathBuf, Vec<OcrModelFile>)> {
    let dir = model_dir()?;
    let files = files_in(&dir);
    Some((dir, files))
}

/// Downloads every model file that is missing or has another content, and gives
/// the path of the model manifest. Call it from a Tokio runtime.
pub async fn fetch_ocr_models() -> Result<PathBuf, String> {
    let dir = model_dir().ok_or("no cache directory for the OCR models")?;
    for file in files_in(&dir) {
        if file.state == OcrModelState::Different {
            std::fs::remove_file(&file.path)
                .map_err(|e| format!("{}: {e}", file.path.display()))?;
        }
    }
    fetch(&dir, HOST).await
}

fn model_dir() -> Option<PathBuf> {
    Some(cache_dir()?.join("chemilva/ocr-v6-small"))
}

fn files_in(dir: &Path) -> Vec<OcrModelFile> {
    let mut out = Vec::new();
    for model in &MODELS {
        let sums = [
            ("inference.onnx", Some(model.model_sha256)),
            ("dict.txt", model.dict_sha256),
        ];
        for (name, sha256) in sums {
            let Some(sha256) = sha256 else { continue };
            let path = dir.join(model.name).join(name);
            let state = match std::fs::read(&path) {
                Ok(bytes) if digest(&bytes) == sha256 => OcrModelState::Ready,
                Ok(_) => OcrModelState::Different,
                Err(_) => OcrModelState::Missing,
            };
            out.push(OcrModelFile {
                path,
                revision: model.revision,
                sha256,
                state,
            });
        }
    }
    out
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn cache_dir() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Caches"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|home| home.join(".cache")))
    }
}

async fn fetch(dir: &Path, host: &str) -> Result<PathBuf, String> {
    let mut client = None;
    for model in &MODELS {
        let target = dir.join(model.name);
        let onnx = target.join("inference.onnx");
        let dict = target.join("dict.txt");
        let need_onnx = !onnx.is_file();
        let need_dict = model.dict_sha256.filter(|_| !dict.is_file());
        if !need_onnx && need_dict.is_none() {
            continue;
        }
        let client = match &client {
            Some(client) => client,
            None => {
                tracing::warn!(
                    "downloading the OCR models once (about 44 MB) to {}",
                    dir.display()
                );
                client.insert(
                    crate::http_client_builder()
                        .connect_timeout(Duration::from_secs(10))
                        .read_timeout(Duration::from_secs(30))
                        .build()
                        .map_err(|e| e.to_string())?,
                )
            }
        };
        let base = format!("{host}/{}/resolve/{}", model.name, model.revision);
        if need_onnx {
            let bytes = get(client, &format!("{base}/inference.onnx")).await?;
            store(&onnx, &bytes, model.model_sha256)?;
        }
        if let Some(sha256) = need_dict {
            let yaml = get(client, &format!("{base}/inference.yml")).await?;
            let labels = character_dict(&String::from_utf8_lossy(&yaml));
            store(&dict, labels.as_bytes(), sha256)?;
        }
    }
    let manifest = dir.join("models.toml");
    if std::fs::read(&manifest).ok().as_deref() != Some(MANIFEST.as_bytes()) {
        write(&manifest, MANIFEST.as_bytes())?;
    }
    Ok(manifest)
}

/// Waits as long as the server asks when it has had too many requests, which
/// happens where many users share one address.
async fn get(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    for _ in 0..4 {
        let response = client.get(url).send().await.map_err(|e| e.to_string())?;
        if response.status() != reqwest::StatusCode::TOO_MANY_REQUESTS {
            let response = response.error_for_status().map_err(|e| e.to_string())?;
            let body = response.bytes().await.map_err(|e| e.to_string())?;
            return Ok(body.into());
        }
        let seconds = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok()?.parse().ok())
            .unwrap_or(5);
        if seconds > MAX_WAIT_SECONDS {
            break;
        }
        tokio::time::sleep(Duration::from_secs(seconds)).await;
    }
    Err(format!("{url}: too many requests, try again later"))
}

fn store(path: &Path, bytes: &[u8], sha256: &str) -> Result<(), String> {
    if digest(bytes) != sha256 {
        return Err(format!("{}: checksum does not match", path.display()));
    }
    write(path, bytes)
}

/// The file gets its name only when whole, also with two processes at once.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let run = || {
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(bytes)?;
        file.persist(path)?;
        Ok(())
    };
    run().map_err(|e: std::io::Error| format!("{}: {e}", path.display()))
}

/// `PostProcess.character_dict`, one label on each line. The checksum rejects
/// the result if a label is ever read wrongly.
fn character_dict(yaml: &str) -> String {
    let mut out = String::new();
    let labels = yaml
        .split('\n')
        .skip_while(|line| line.trim() != "character_dict:")
        .skip(1)
        .map_while(|line| line.strip_prefix("  - "));
    for label in labels {
        let quoted = |q| label.strip_prefix(q).and_then(|l| l.strip_suffix(q));
        if let Some(inner) = quoted('\'') {
            out.push_str(&inner.replace("''", "'"));
        } else if let Some(inner) = quoted('"') {
            out.push_str(&serde_json::from_str::<String>(label).unwrap_or(inner.to_string()));
        } else {
            out.push_str(label);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn the_manifest_names_the_same_files() {
        for model in &MODELS {
            let sums = [Some(model.model_sha256), model.dict_sha256];
            for value in sums
                .into_iter()
                .flatten()
                .chain([model.name, model.revision])
            {
                assert!(MANIFEST.contains(value), "{value}");
            }
        }
        assert_eq!(MANIFEST.matches("sha256 = ").count(), 5);
    }

    #[test]
    fn each_file_is_told_missing_or_different() {
        let dir = tempfile::tempdir().unwrap();
        let onnx = dir.path().join(MODELS[0].name).join("inference.onnx");
        write(&onnx, b"x").unwrap();
        let files = files_in(dir.path());
        assert_eq!(files.len(), 5);
        for file in files {
            let expected = if file.path == onnx {
                OcrModelState::Different
            } else {
                OcrModelState::Missing
            };
            assert_eq!(file.state, expected, "{}", file.path.display());
        }
    }

    #[test]
    fn labels_are_read_from_the_model_description() {
        let yaml = "PostProcess:\n  name: CTC\n  character_dict:\n  - 一\n  - ''''\n  - '!'\n  - \"\\u3000\"\n  - '\nOther:\n  - x\n";
        assert_eq!(character_dict(yaml), "一\n'\n!\n\u{3000}\n'\n");
    }

    #[tokio::test]
    async fn a_file_with_another_content_is_not_kept() {
        let server = MockServer::start().await;
        Mock::given(wiremock::matchers::any())
            .respond_with(ResponseTemplate::new(200).set_body_string("something else"))
            .expect(1)
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let error = fetch(dir.path(), &server.uri()).await.unwrap_err();
        assert!(error.contains("checksum does not match"), "{error}");
        assert!(!dir
            .path()
            .join("PP-OCRv6_small_det_onnx/inference.onnx")
            .exists());
    }

    #[tokio::test]
    async fn a_busy_server_is_asked_again_when_it_says() {
        let server = MockServer::start().await;
        let busy = ResponseTemplate::new(429).insert_header("retry-after", "0");
        Mock::given(wiremock::matchers::any())
            .respond_with(busy)
            .up_to_n_times(2)
            .mount(&server)
            .await;
        Mock::given(wiremock::matchers::any())
            .respond_with(ResponseTemplate::new(200).set_body_string("model"))
            .mount(&server)
            .await;
        let client = crate::http::test_client();
        assert_eq!(get(&client, &server.uri()).await.unwrap(), b"model");
    }

    #[tokio::test]
    async fn files_already_there_need_no_network() {
        let dir = tempfile::tempdir().unwrap();
        for model in &MODELS {
            for file in ["inference.onnx", "dict.txt"] {
                write(&dir.path().join(model.name).join(file), b"x").unwrap();
            }
        }
        let manifest = fetch(dir.path(), "http://127.0.0.1:1").await.unwrap();
        assert_eq!(std::fs::read_to_string(manifest).unwrap(), MANIFEST);
    }
}
