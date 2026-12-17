# Update check

Settings → System can look up the latest version of Browsers.
The app asks https://updates.browsers.software/ and trusts only `resources/tuf/root.json`,
which is built into the binary.
The code is in `src/update_check.rs`.

The site is a [TUF](https://theupdateframework.io/) repository on GitHub Pages.
`update-metadata.yml` signs and publishes it, using the scripts in this directory.

- When a version is tagged, the release workflow publishes that version.
- Every Monday the current one is signed again, as the metadata is valid for 30 days.

To publish by hand, or to renew without a new version:

```sh
gh workflow run update-metadata.yml -f version=1.0.9
gh workflow run update-metadata.yml
```

To see what the site announces (this also checks the signatures):

```sh
tuftool download out --root resources/tuf/root.json \
  --metadata-url https://updates.browsers.software/metadata/ \
  --targets-url https://updates.browsers.software/targets/ \
  --target-name latest-version.json && cat out/latest-version.json
```

## Things to watch

- `root.json` expires on 2027-12-15, after which the check stops working.
  The weekly workflow starts failing 60 days before that.
- GitHub turns off scheduled workflows after 60 days without activity in the repository.
  If that happens, enable it again and run it once by hand.
- Don't replace `root.json` with a different key. Released apps would no longer trust the site.
