# Release and updater

Unsigned development installers can be built with no release credentials. The unsigned build intentionally has no updater artifacts. Signed update candidates require dedicated product keys and an existing Vercel Blob public store.

1. Generate new signing keys with `npx tauri signer generate -w ~/.tauri/hunia-cast.key`; protect the private key and back it up securely.
2. GitHub repository variables: HUNIA_CAST_UPDATE_BASE_URL (public Blob HTTPS origin only, not the path) and HUNIA_CAST_UPDATE_PUBLIC_KEY (contents of the public key).
3. GitHub Actions secrets: HUNIA_CAST_SIGNING_PRIVATE_KEY (private key contents), HUNIA_CAST_SIGNING_PRIVATE_KEY_PASSWORD. Never reuse Hunia UI's key or copy credentials into Git.
4. Run Build Installer manually with signed=true. Hosted Windows runner is the default; choose oneisland-windows only once that runner is registered to Hunia Cast and verified. For manual dispatch, GitHub requires the workflow to exist on the default branch.
5. Download the installer and associated .sig from artifacts. Test the installer and the signed update with a lower version on a non-production Windows machine. Tauri updater signatures are not Windows Authenticode signing; SmartScreen warnings may remain.
6. In a trusted local environment set BLOB_READ_WRITE_TOKEN and HUNIA_CAST_UPDATE_BASE_URL; explicitly set HUNIA_CAST_CONFIRM_PUBLISH=YES. Run `npm run publish:update -- <setup.exe> <setup.exe.sig>` **only** with artifacts built from this exact version. The script uploads an immutable binary then switches the alpha manifest. Actual publishing is manual; no automatic upload runs on PR/push.
7. Verify that the manifest and installer URLs are accessible and the new version is detected and verified. Do not publish if Windows test fails.

Endpoint: `https://<store>.public.blob.vercel-storage.com/hunia-cast/alpha/latest.json`. A different folder, identifier and signing key keep the updater separate from Hunia UI.
