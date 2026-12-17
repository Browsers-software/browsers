//! Downloads the update of the app, which is the archive of a release.
//! The TUF metadata lists the archive with its length and hash, and tough checks both.
//! The archive itself is on the GitHub release, and the metadata says where.

// Used by the update button, which comes in the next stage.
#![allow(dead_code)]

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex};

use futures_util::{Stream, StreamExt};
use tough::{
    Bytes, HttpTransport, TargetName, Transport, TransportError, TransportStream, async_trait,
};
use url::Url;

use crate::paths;
use crate::update_check::{self, PLATFORM, REPOSITORY_URL, TRUSTED_ROOT};

// The metadata says where an archive is, but only in this place.
// A stolen signing key then still needs a way into the releases of the project.
const DOWNLOAD_HOST: &str = "github.com";
const DOWNLOAD_PATH_PREFIX: &str = "/browsers-software/";

pub(crate) struct Download {
    pub version: String,
    pub path: PathBuf,
}

/// Downloads the newest release that this macOS can run into `destination`.
/// Nothing is returned if the check is off for this build, or if no release fits.
/// Blocks on network requests, so call it off the UI thread.
pub(crate) fn download_update(destination: &Path) -> Result<Option<Download>, Box<dyn Error>> {
    if !update_check::is_available() {
        return Ok(None);
    }

    let datastore = paths::get_cache_root_dir().join("tuf");
    std::fs::create_dir_all(&datastore)?;

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(download_newest(
            TRUSTED_ROOT,
            Url::parse(REPOSITORY_URL)?,
            ReleaseTransport::new(Box::new(HttpTransport::default())),
            &datastore,
            update_check::running_os(),
            is_allowed_download,
            destination,
        ))
}

fn is_allowed_download(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some(DOWNLOAD_HOST)
        && url.path().to_lowercase().starts_with(DOWNLOAD_PATH_PREFIX)
}

async fn download_newest(
    root: &[u8],
    repository_url: Url,
    transport: ReleaseTransport,
    datastore: &Path,
    os: Option<[u64; 3]>,
    is_allowed: impl Fn(&Url) -> bool,
    destination: &Path,
) -> Result<Option<Download>, Box<dyn Error>> {
    let repository =
        update_check::load_repository(root, repository_url, transport.clone(), datastore).await?;
    let Some(release) = update_check::newest_release(&repository, PLATFORM, os).await? else {
        return Ok(None);
    };

    // the name becomes a file name, so it must not be a path
    let archive = release.archive.as_ref().ok_or("the release has no archive")?;
    if Path::new(archive).file_name() != Some(archive.as_ref()) {
        return Err(format!("{archive} is not a file name").into());
    }

    let url = Url::parse(release.url.as_deref().unwrap_or_default())?;
    if !is_allowed(&url) {
        return Err(format!("{url} is not a place to download an update from").into());
    }
    transport.set_archive(archive, url);

    let stream = repository
        .read_target(&TargetName::new(archive)?)
        .await?
        .ok_or("repository does not list the archive")?;

    // Written under another name first, so that half an archive is never taken for a whole one.
    // tough checks the length and hash when the stream ends, and the data must not be used if it fails.
    std::fs::create_dir_all(destination)?;
    let path = destination.join(archive);
    let partial_path = destination.join(format!("{archive}.part"));
    if let Err(e) = save(stream, &partial_path).await {
        let _ = std::fs::remove_file(&partial_path);
        return Err(e);
    }
    std::fs::rename(&partial_path, &path)?;

    Ok(Some(Download {
        version: release.version,
        path,
    }))
}

async fn save<E: Error + 'static>(
    stream: impl Stream<Item = Result<Bytes, E>>,
    path: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut stream = pin!(stream);
    let mut file = File::create(path)?;
    while let Some(chunk) = stream.next().await {
        file.write_all(&chunk?)?;
    }
    Ok(())
}

/// Fetches files like any other transport, apart from the archive that is being downloaded.
/// With consistent snapshots, tough asks for it as targets/<sha256>.<archive name>.
/// It is not there, but where the release says, which is set by `set_archive`.
/// Whatever comes back is still checked against the signed length and hash.
#[derive(Debug, Clone)]
struct ReleaseTransport {
    inner: Box<dyn Transport>,
    // the target name of the archive and where it is, shared by the clones of the transport
    archive: Arc<Mutex<Option<(String, Url)>>>,
}

impl ReleaseTransport {
    fn new(inner: Box<dyn Transport>) -> ReleaseTransport {
        ReleaseTransport {
            inner,
            archive: Arc::new(Mutex::new(None)),
        }
    }

    fn set_archive(&self, name: &str, url: Url) {
        *self.archive.lock().unwrap() = Some((name.to_string(), url));
    }

    // None for every URL which is not that of the archive
    fn archive_url(&self, url: &Url) -> Option<Url> {
        let mut segments = url.path_segments()?.rev();
        let file = segments.next()?;
        if segments.next()? != "targets" {
            return None;
        }

        let (hash, name) = file.split_once('.')?;
        let is_hash = hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
        let (archive, archive_url) = self.archive.lock().unwrap().clone()?;
        (is_hash && name == archive).then_some(archive_url)
    }
}

#[async_trait]
impl Transport for ReleaseTransport {
    async fn fetch(&self, url: Url) -> Result<TransportStream, TransportError> {
        let url = self.archive_url(&url).unwrap_or(url);
        self.inner.fetch(url).await
    }
}

#[cfg(test)]
mod tests {
    use tough::FilesystemTransport;

    use super::*;
    use crate::update_check::RELEASES_TARGET;
    use crate::update_check::test_support::create_repository;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn transport() -> ReleaseTransport {
        let transport = ReleaseTransport::new(Box::new(FilesystemTransport));
        let url = Url::parse("https://example.com/release/app.tar.gz").unwrap();
        transport.set_archive("browsers_mac_1.0.9.tar.gz", url);
        transport
    }

    fn archive_url(url: &str) -> Option<String> {
        transport()
            .archive_url(&Url::parse(url).unwrap())
            .map(|url| url.to_string())
    }

    #[test]
    fn the_archive_is_fetched_from_where_the_release_says() {
        assert_eq!(
            archive_url(&format!(
                "https://updates.example.com/targets/{HASH}.browsers_mac_1.0.9.tar.gz"
            )),
            Some("https://example.com/release/app.tar.gz".to_string())
        );
    }

    #[test]
    fn other_files_are_fetched_where_they_are() {
        let site = "https://updates.example.com";
        assert_eq!(archive_url(&format!("{site}/metadata/timestamp.json")), None);
        assert_eq!(archive_url(&format!("{site}/metadata/3.targets.json")), None);
        assert_eq!(
            archive_url(&format!("{site}/targets/{HASH}.releases.json")),
            None
        );
        // another archive than the one that was chosen
        assert_eq!(
            archive_url(&format!("{site}/targets/{HASH}.browsers_mac_1.0.8.tar.gz")),
            None
        );
        // not in the targets directory
        assert_eq!(
            archive_url(&format!("{site}/{HASH}.browsers_mac_1.0.9.tar.gz")),
            None
        );
        // not a hash
        assert_eq!(
            archive_url(&format!("{site}/targets/abc.browsers_mac_1.0.9.tar.gz")),
            None
        );
    }

    #[test]
    fn nothing_is_redirected_until_an_archive_is_chosen() {
        let transport = ReleaseTransport::new(Box::new(FilesystemTransport));
        let url = format!("https://updates.example.com/targets/{HASH}.browsers_mac_1.0.9.tar.gz");
        assert_eq!(transport.archive_url(&Url::parse(&url).unwrap()), None);
    }

    #[test]
    fn only_the_places_of_the_project_are_allowed() {
        let allowed = |url: &str| is_allowed_download(&Url::parse(url).unwrap());
        let release =
            "https://github.com/Browsers-software/browsers/releases/download/1.0.9/a.tar.gz";
        assert!(allowed(release));
        // the account name of GitHub has no case
        assert!(allowed(
            &release.replace("Browsers-software", "browsers-SOFTWARE")
        ));

        assert!(!allowed(&release.replace("https", "http")));
        assert!(!allowed(
            "https://example.com/Browsers-software/browsers/a.tar.gz"
        ));
        assert!(!allowed(
            "https://github.com/someone-else/browsers/releases/download/1.0.9/a.tar.gz"
        ));
        assert!(!allowed(
            "https://github.com/Browsers-software.evil/browsers/a.tar.gz"
        ));
        assert!(!allowed(
            "https://github.com.evil.com/Browsers-software/browsers/a.tar.gz"
        ));
        assert!(!allowed(
            "https://github.com@evil.com/Browsers-software/browsers/a.tar.gz"
        ));
        assert!(!allowed("file:///Browsers-software/a.tar.gz"));
    }

    // what the release calls the file, which the app must not need to know
    const ASSET: &str = "whatever-the-release-calls-it.tar.gz";

    // The archives are on the releases, and the repository holds only what lists them,
    // like the real one.
    struct Fixture {
        dir: tempfile::TempDir,
        root: Vec<u8>,
    }

    impl Fixture {
        // the releases are (version, minimum macOS, archive)
        fn new(releases: &[(&str, &str, &[u8])]) -> Fixture {
            let dir = tempfile::tempdir().unwrap();

            let list = releases
                .iter()
                .map(|(version, min_os, _)| {
                    let url = Url::from_file_path(Self::asset_path(dir.path(), version)).unwrap();
                    format!(
                        r#"{{"version":"{version}","archive":"browsers_mac_{version}.tar.gz","min_os":"{min_os}","url":"{url}"}}"#
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let list = format!(r#"{{"macos":[{list}]}}"#);

            let names: Vec<String> = releases
                .iter()
                .map(|(version, _, _)| format!("browsers_mac_{version}.tar.gz"))
                .collect();
            let mut targets: Vec<(&str, &[u8])> = vec![(RELEASES_TARGET, list.as_bytes())];
            targets.extend(
                names
                    .iter()
                    .zip(releases)
                    .map(|(name, (_, _, archive))| (name.as_str(), *archive)),
            );
            let root = create_repository(dir.path(), &targets);

            for (version, _, archive) in releases {
                for entry in std::fs::read_dir(dir.path().join("repository/targets")).unwrap() {
                    let path = entry.unwrap().path();
                    if path
                        .to_string_lossy()
                        .ends_with(&format!(".browsers_mac_{version}.tar.gz"))
                    {
                        std::fs::remove_file(path).unwrap();
                    }
                }
                let asset = Self::asset_path(dir.path(), version);
                std::fs::create_dir_all(asset.parent().unwrap()).unwrap();
                std::fs::write(asset, archive).unwrap();
            }

            Fixture { dir, root }
        }

        fn asset_path(dir: &Path, version: &str) -> PathBuf {
            dir.join("releases").join(version).join(ASSET)
        }

        fn archive_path(&self, version: &str) -> PathBuf {
            Self::asset_path(self.dir.path(), version)
        }

        fn download(&self, os: [u64; 3]) -> Result<Option<Download>, Box<dyn Error>> {
            self.download_from(os, |_| true)
        }

        fn download_from(
            &self,
            os: [u64; 3],
            is_allowed: impl Fn(&Url) -> bool,
        ) -> Result<Option<Download>, Box<dyn Error>> {
            let os = Some(os);
            let datastore = tempfile::tempdir().unwrap();
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(download_newest(
                    &self.root,
                    Url::from_directory_path(self.dir.path().join("repository")).unwrap(),
                    ReleaseTransport::new(Box::new(FilesystemTransport)),
                    datastore.path(),
                    os,
                    is_allowed,
                    &self.dir.path().join("downloads"),
                ))
        }

        fn downloaded_files(&self) -> usize {
            std::fs::read_dir(self.dir.path().join("downloads"))
                .map(|entries| entries.count())
                .unwrap_or(0)
        }
    }

    #[test]
    fn downloads_the_newest_release_that_fits() {
        let fixture = Fixture::new(&[
            ("1.0.9", "10.12.0", b"the old app"),
            ("1.0.10", "11.0.0", b"the new app"),
        ]);

        let download = fixture.download([14, 0, 0]).unwrap().unwrap();
        assert_eq!(download.version, "1.0.10");
        assert_eq!(std::fs::read(&download.path).unwrap(), b"the new app");

        let download = fixture.download([10, 15, 0]).unwrap().unwrap();
        assert_eq!(download.version, "1.0.9");
        assert_eq!(std::fs::read(&download.path).unwrap(), b"the old app");
    }

    #[test]
    fn downloads_nothing_when_no_release_fits() {
        let fixture = Fixture::new(&[("1.0.10", "11.0.0", b"the new app")]);

        assert!(fixture.download([10, 15, 0]).unwrap().is_none());
        assert_eq!(fixture.downloaded_files(), 0);
    }

    #[test]
    fn refuses_an_archive_that_was_changed() {
        let fixture = Fixture::new(&[("1.0.9", "10.12.0", b"the real app")]);
        // as long as the real one, so that only the hash tells them apart
        std::fs::write(fixture.archive_path("1.0.9"), b"the evil app").unwrap();

        assert!(fixture.download([14, 0, 0]).is_err());
        assert_eq!(fixture.downloaded_files(), 0);
    }

    #[test]
    fn refuses_an_archive_that_is_cut_short() {
        let fixture = Fixture::new(&[("1.0.9", "10.12.0", b"the real app")]);
        std::fs::write(fixture.archive_path("1.0.9"), b"the real").unwrap();

        assert!(fixture.download([14, 0, 0]).is_err());
        assert_eq!(fixture.downloaded_files(), 0);
    }

    #[test]
    fn refuses_an_archive_with_something_added() {
        let fixture = Fixture::new(&[("1.0.9", "10.12.0", b"the real app")]);
        std::fs::write(fixture.archive_path("1.0.9"), b"the real app and more").unwrap();

        assert!(fixture.download([14, 0, 0]).is_err());
        assert_eq!(fixture.downloaded_files(), 0);
    }

    #[test]
    fn fails_when_the_release_has_no_archive() {
        let fixture = Fixture::new(&[("1.0.9", "10.12.0", b"the real app")]);
        std::fs::remove_file(fixture.archive_path("1.0.9")).unwrap();

        assert!(fixture.download([14, 0, 0]).is_err());
        assert_eq!(fixture.downloaded_files(), 0);
    }

    // a repository whose releases.json is `list`, with an archive for each of the names
    fn repository_with(list: &str, archives: &[&str]) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let mut targets: Vec<(&str, &[u8])> = vec![(RELEASES_TARGET, list.as_bytes())];
        targets.extend(archives.iter().map(|name| (*name, b"app".as_slice())));
        let root = create_repository(dir.path(), &targets);
        Fixture { dir, root }
    }

    #[test]
    fn refuses_an_archive_name_that_is_a_path() {
        let list = r#"{"macos":[{"version":"1.0.9","archive":"../evil.tar.gz","min_os":"10.12.0","url":"https://github.com/Browsers-software/b/a.tar.gz"}]}"#;

        assert!(repository_with(list, &[]).download([14, 0, 0]).is_err());
    }

    #[test]
    fn refuses_an_address_that_is_not_allowed() {
        let fixture = Fixture::new(&[("1.0.9", "10.12.0", b"the real app")]);

        // the archive is at a file:// address here, which is not GitHub
        assert!(
            fixture
                .download_from([14, 0, 0], is_allowed_download)
                .is_err()
        );
        assert_eq!(fixture.downloaded_files(), 0);
        // and it is fine when that is allowed
        assert!(fixture.download([14, 0, 0]).unwrap().is_some());
    }

    #[test]
    fn offers_nothing_when_no_release_says_where_its_archive_is() {
        let list = r#"{"macos":[{"version":"1.0.9","archive":"browsers_mac_1.0.9.tar.gz","min_os":"10.12.0"}]}"#;
        let fixture = repository_with(list, &["browsers_mac_1.0.9.tar.gz"]);

        assert!(fixture.download([14, 0, 0]).unwrap().is_none());
    }

    #[test]
    fn fails_when_the_repository_has_no_releases() {
        let dir = tempfile::tempdir().unwrap();
        let root =
            create_repository(dir.path(), &[("latest-version.json", br#"{"version":"1.0.9"}"#)]);

        assert!(Fixture { dir, root }.download([14, 0, 0]).is_err());
    }

    // Uses the real repository and the GitHub release of a version that is published there.
    // Run it with: cargo test downloads_a_real_release -- --ignored
    #[test]
    #[ignore = "downloads from the network"]
    fn downloads_a_real_release() {
        let transport = ReleaseTransport::new(Box::new(HttpTransport::default()));
        let datastore = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();

        let download = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(download_newest(
                TRUSTED_ROOT,
                Url::parse(REPOSITORY_URL).unwrap(),
                transport,
                datastore.path(),
                Some([15, 0, 0]),
                is_allowed_download,
                destination.path(),
            ))
            .unwrap()
            .unwrap();

        println!(
            "{} is {} bytes",
            download.version,
            std::fs::metadata(&download.path).unwrap().len()
        );
        assert!(std::fs::metadata(&download.path).unwrap().len() > 1_000_000);
    }
}
