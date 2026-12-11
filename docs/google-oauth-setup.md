# Google OAuth client for the Google Drive backup

The Google Drive backup (System page, **Sichern & Wiederherstellen**, `src/gdrive.rs`) signs in with Google through the OAuth 2.0 flow for desktop apps. It needs one OAuth client of the type **Desktop app**. Creating it is free, and no server is involved: the launcher talks to Google directly.

The client ID and client secret are compiled into the exe from two environment variables:

- `LARP_GOOGLE_CLIENT_ID`
- `LARP_GOOGLE_CLIENT_SECRET`

Without them the build still works; the Google Drive section then shows "In dieser Version nicht verfügbar". The secret of a desktop client is not confidential (Google says so for installed apps: anyone can read it from the exe). PKCE protects the sign-in instead. Still, keep it in repository secrets rather than in the source.

## 1. Create the project

1. Open the [Google Cloud Console](https://console.cloud.google.com/) and sign in with the Google account that will own the client.
2. In the project picker at the top, choose **New project**, name it `larp Launcher`, and create it. Select it afterwards.
3. No billing account is needed.

## 2. Enable the Google Drive API

1. Go to **APIs & Services → Library**.
2. Search for **Google Drive API**, open it and click **Enable**.

## 3. Configure the OAuth consent screen

1. Go to **APIs & Services → OAuth consent screen** (in the newer console: **Google Auth Platform → Branding / Audience / Data access**).
2. User type / audience: **External**.
3. App information: app name `larp Launcher`, user support email (your address), developer contact email (your address). A logo is optional; adding one triggers a brand review, so leave it out unless you want that.
4. Scopes (**Data access**): add only `https://www.googleapis.com/auth/drive.file` ("See, edit, create and delete only the specific Google Drive files you use with this app"). `openid` and `email` are basic scopes and need not be listed. Do not add `drive`, `drive.readonly` or other Drive scopes.
5. Publishing status (**Audience**): click **Publish app** to move it from **Testing** to **In production**. This matters: in Testing, only listed test users can sign in and their sign-ins expire after 7 days.

`drive.file`, `openid` and `email` are non-sensitive scopes, so the app needs no verification review for them. Google's "Google hasn't verified this app" warning applies only to apps that request sensitive or restricted scopes, which this app does not.

## 4. Create the OAuth client

1. Go to **APIs & Services → Credentials** (or **Google Auth Platform → Clients**).
2. **Create credentials → OAuth client ID**.
3. Application type: **Desktop app**. Name: `larp Launcher`.
4. Click **Create** and copy the **Client ID** (`….apps.googleusercontent.com`) and the **Client secret**. The secret can also be downloaded as JSON later.

A desktop client needs no redirect URI: Google accepts the loopback address `http://127.0.0.1:<any port>/` that the launcher uses.

## 5. Add the GitHub secrets

In the repository on GitHub: **Settings → Secrets and variables → Actions → New repository secret**:

- `LARP_GOOGLE_CLIENT_ID`: the client ID
- `LARP_GOOGLE_CLIENT_SECRET`: the client secret

`.github/workflows/release.yml` (and the release build in `ci.yml`) pass them to `cargo build --release`. Pull requests from forks get no secrets; those builds then simply show Google Drive as unavailable.

## 6. Local builds

Set the variables before building (PowerShell):

```powershell
$env:LARP_GOOGLE_CLIENT_ID = "1234-abc.apps.googleusercontent.com"
$env:LARP_GOOGLE_CLIENT_SECRET = "GOCSPX-…"
cargo build --release
```

`build.rs` rebuilds when they change. Tests do not need them.

## What the launcher does with it

- Opens `https://accounts.google.com/o/oauth2/v2/auth` in the system browser (code flow with PKCE S256, a random `state`, scopes `openid email https://www.googleapis.com/auth/drive.file`) and listens on `127.0.0.1` on a free port for exactly one redirect with that `state`, for at most 5 minutes.
- Exchanges the code at `https://oauth2.googleapis.com/token`, keeps the refresh token in the Windows Credential Manager (target `larp-launcher/google-drive`; on Linux the keyring, through `secret-tool`) and only the account's email in `launcher.json`.
- Uses `https://www.googleapis.com/drive/v3` and `/upload/drive/v3` for the folder "larp Launcher Backups", the uploads, the list, downloads and moving old backups to the trash.
- **Abmelden** revokes the token at `https://oauth2.googleapis.com/revoke` and deletes the credential.

Users can also remove the launcher's access at any time on <https://myaccount.google.com/permissions>.
