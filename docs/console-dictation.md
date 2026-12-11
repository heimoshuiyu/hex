# OpenCode Console dictation

OpenCode Console is a first-class Speech model card, not a Labs feature. It
sends ordinary listener dictation (a shortcut, or `hex dictation`) to the
signed-in Console model while Meetings, Annotate, the local API
(`/dictations`, `/streams`, and `/transcriptions`), and local model
preparation stay local.


General's Speech model picker includes an **OpenCode Console** card alongside
the local cards; it is not a Labs feature and has no Labs switch or separate
Backend control. While Local is selected the card is a compact entry whose
**Use** selects Console and expands its account, catalog, variant, Refresh
models, Clipboard, and Screenshot controls. Opening Compare under Local starts
no Console session or catalog read. Choosing any local card selects Local. The
persisted `remote_transcription.backend` field is only that card-selection
state, defaulting to Local. The ordinary `transcription` pair remains the
retained local choice, so returning from Console does not download or replace
it. While Console is selected, no local card reads In use, General names the
Console model and account state, and the local Language row is hidden.

On macOS's menu bar, Speech Model lists **OpenCode Console** above the downloaded
models. From Local, a saved session and model let it select Console and keep
the local pair; without one it opens General's Console card to sign in and
pick one. While Console is selected without a usable session and pair, the row
stays enabled and choosing it opens General's Console card to fix it. While
Console runs no local row is checked, and choosing one saves Local before it
prepares, so returning from Console does not download or replace the pair. The
picker, a local model row, `hex model use`, and the Labs model-switch shortcut
all save Local before local work starts; automatic keyboard and app switching
starts no local preparation while Console is selected. A failed save leaves
Console selected and starts no local work.

The source choice is pinned before the capture's audio stream begins; a later
capture sees a card change. A missing Console model or login is an explicit
failure, never a silent fallback to local inference. Local keeps every existing
path. A `hex dictation` capture shares the shortcut path. Meetings, Annotate,
local API `/dictations`, `/streams`, and `/transcriptions` never use the
Console backend. Console has no `TranscriptionModelId` and does not enter
local downloads, readiness, recents, or model lifecycle.

```ts
Console dictation capture
├── Start -> pin provider/model/variant and independently enabled context
│   -> no local live stream, model load, unload, or reload for this capture
├── Release -> bounded context finish -> serial RemoteWorker queue
│   -> two waiting requests plus one active request; excess work fails safely
│   -> one non-streaming Chat Completions request, source=remote
│   -> inference wait -> ordered processing/History/paste as usual
└── Busy, missing model/login, deadline, cancellation, or HTTP/provider error
    -> visible privacy-safe failure; a newer microphone capture still starts
```

On Linux and Windows the output worker finishes the pinned context and submits
the request; on macOS the existing dictation inference worker does, so the
shortcut path never waits for an attachment or the network. macOS's remote
network wait does not hold the local dictation inference guard, so Meetings and
Annotate can use their own local model meanwhile. One 300-second deadline
starts at submission and covers queue wait plus the HTTP exchange, itself
capped at 120 seconds; a cancelled queued job never runs, and a panicking or
stopped worker fails its waiter instead of hanging.

Sign in uses Console's device authorization: the card shows the user code and
same-origin verification URL, opens that URL, and polls until approval,
cancellation, or expiry. Login, refresh, catalog, and logout run on background
threads. There is no URL or API-key field. UI and all dictation workers clone
one process-wide Console/session owner, which single-flights refresh. A 401 may
be replayed only inside the same device-login family; a new login, logout, or
invalidated session reports `session changed` instead of sending the old
recording under another account. The owner-only session file refuses symlinks;
logout unlinks only the session path and never resolves or removes a link's
target. No token, device code, transcript, clipboard text, image, base64 body,
or full verification URL is logged.

The live catalog is grouped by provider, then model. It requires text output
and audio input compatible with the WAV Hex sends (generic audio, `audio/*`, or
`audio/wav`). Screenshot selection also requires generic image, `image/*`, or
`image/jpeg`; audio/MPEG-only and PNG-only declarations are not treated as
WAV/JPEG support. OpenCode-managed Free-only entries are excluded without
removing zero-priced BYOK/self-hosted models.

A model's reasoning variants come only from its catalog
`capabilities.reasoning.effort` list when `supported` is true: IDs are
trimmed, empty values and the `default` pseudo-choice are dropped, duplicates
are removed, and the catalog's order is kept. The Variant row offers translated
**Default** first, then those IDs; Default stores an empty variant and sends no
`reasoning_effort`. Choosing an ID stores it and adds one top-level
`reasoning_effort` to the Chat Completions body, leaving `model` as the same
wire ID (never `model#variant`). Hex does not read `/api/v2/config` overlays.
Changing provider or model, or choosing **Choose a model**, clears the variant
with the model; a Screenshot clear does too. A saved variant the current catalog
no longer lists is shown and sent as its own ID, never silently shown as
Default; the worker may send it without a catalog and lets Console validate it.

When a successful catalog load finds no valid saved provider, General selects
`opencode` / `gemini-4-hydrogen`, then the first compatible `opencode`
model, then the first compatible model in catalog order. The first catalog
after a sign-in, and the first catalog for an already-signed-in older config
whose model is empty, selects that preferred model and, when the model offers
a `low` effort, stores that variant; a model without `low` keeps Default. A
valid saved pair is never replaced. A deliberate **Choose a model**, provider
switch, or Screenshot-incompatible clear suppresses that default until a
concrete model is chosen or a new sign-in, so Refresh never fills the model
back in; choosing a concrete model clears the suppression. This suppression is
runtime-only and is not persisted. A known provider whose model no longer
exists or is filtered by Screenshot keeps that provider and clears only its
model and variant. Turning
Screenshot on clears the model and variant only when the loaded catalog does
not confirm that exact pair as image-capable; an image-capable pair survives
both directions of the switch, while an audio-only, delisted, or not-yet-loaded
model is cleared conservatively. Turning Screenshot off never changes the
selection.

Clipboard and Screenshot are independent, default-off opt-ins on the Console
card. Collection starts with the recording on helper threads, is bounded at
submission by a shared two-second cap, and belongs only to that recording.
Clipboard text is capped at 16 KiB and only plain-text clipboard MIME types
are requested, so an image-only or other binary clipboard is empty rather than
decoded as text; every focused-window JPEG is capped at
2 MiB and has a long edge of at most 1280 pixels. macOS uses ScreenCaptureKit;
turning Screenshot on uses the existing watched Screen Recording state and
permission control. When that read is Off, Hex asks macOS once per process, on a
background thread, to register Hex and show its Screen Recording prompt and
settings entry; a granted read never requests, and later checks do not
request again. A denial leaves the switch on and shows the shared Screen
Recording control: **Allow** opens System Settings with the guide (**Still
grey? Fix it** clears a stale entry), a grant made there appears in the watched
read within seconds, and a grant that needs a restart offers **Restart Hex**. A
capture without the grant still fails closed. Linux offers the Screenshot
switch with an explicit support matrix: X11 uses `_NET_ACTIVE_WINDOW` and
`XGetImage`; Sway 1.12+, river, wayfire, and labwc use only their approved
foreign-toplevel/image-copy protocols; KDE uses KWin's ScreenShot2 active-window
call. GNOME on Wayland, Hyprland, niri, and unknown Wayland desktops return
Unsupported; an X11 session uses the X11 path. This is not a claim that every
Wayland compositor is supported, and no unknown environment gets a full-screen
or portal fallback. Windows captures the focused window through
Windows.Graphics.Capture: one frame of the window in front at the shortcut's
press, with no picker and no permission prompt. That one-shot reads the frame
back through a staging texture and scales it on the CPU, so it does not enter
the Annotate recorder's scaler or need a D3D11 video processor. Its 1.2-second
budget covers only the wait for that frame: creating the capture device and
session before it, and encoding the JPEG after it, are outside that budget.
Clipboard works on all three. A requested capture that is unsupported, denied,
timed out, or fails aborts the request before any audio/context is sent and
shows a safe status rather than pretending the attachment was included. The
backend budgets are 1.2 seconds for X11, Sway, and Windows' frame wait (after
its device and session setup) and 1.5 seconds for KDE; the shared two-second
cap is counted from submission, so a backend still working then has only the
remainder, and a late result is detached, never reused. Only a Disabled
screenshot is omitted; Empty or any other non-captured screenshot state aborts
the request. Empty clipboard content still means no text part. No attachment
is written to disk, History, or the clipboard. A successful request logs one
INFO metadata line after collection and one after preparation: attachment
statuses, byte counts, part count, the attached reasoning variant (or
`default`), and the exact body size (comparable to the server's content
length), never text, media bytes, session id, or token.

Console is whole-clip and non-streaming: hotkey live words, Faster live text,
Stop phrase, and Linux live-typing previews are unavailable; the Live text,
Faster live text, and Stop phrase cards say so. Output processing, personal
transforms, History, and paste are unchanged. `source=remote` distinguishes
its logs from local `offline`. On macOS submission time remains the end-to-end
latency origin and inference waiting has a separate start, so earlier output
work cannot inflate it; Linux and Windows keep their single output worker's
baseline timing.

Checks: `the_console_card_is_the_only_runtime_opt_in`,
`the_console_card_selects_remote_and_a_local_card_selects_local`,
`console_menu_entry_is_checked_and_named_only_while_console_runs`,
`console_menu_needs_a_signed_in_saved_model`,
`a_local_model_stays_clickable_while_console_dictates`, the catalog
fixtures in `console::catalog`, the session-family/symlink tests in
`console::session`, request-shape and `Source::Remote` tests, serial queue,
cancellation, panic, and timeout tests in `transcription::remote_worker`,
provider/image UI filter, variant-choice/stale-variant, and default-model
tests, pure Linux backend-dispatch/error-mapping tests, and the General Console
picker goldens. A real Linux Console smoke succeeded before this UI move; no
new production inference is claimed for the move.

Real Linux capture checks on 2026-11-29 covered headless Sway 1.12 on wlroots
0.20.2 (native xdg_toplevel pixels, scaling, focus, and clipboard
text/image/mixed/empty), Xvfb + i3 X11 window pixels and clipboard (including
the fixed xclip binary-served-as-`STRING` guard, 156/156 checks), KWin 6.7.5
ScreenShot2 capture with its authorization and alpha paths plus
ext-data-control clipboard, and a physical Sway XWayland BGR888 window that
reached Console with HTTP 200. These are Linux proof only: KWin 6.8, other
wlroots compositors, HiDPI/multi-output, GNOME Wayland (Unsupported), and macOS
remain unverified. A Windows run on 2026-11-30 covered the same focused-window path on
Windows 10 LTSC 21H2 with WARP and no GPU, including the Hex attachment chain
up to the request it prepared before signing out
([windows](windows.md)); protected windows, HDR, and ARM64 remain
unverified there. Real device login, real microphone-to-Console dictation, the
macOS menu bar's Console row, and three-OS end-to-end coverage remain unverified
here.

## Isolation From Annotate, Meetings, and Local Models

Choosing OpenCode Console in General's Speech model picker does not reroute
Annotate narration: Annotate always uses the local speech engine. Console's
separate optional frontmost-window attachment uses a quiet ScreenCaptureKit
read on macOS, the approved Linux X11, Sway 1.12+/river/wayfire/labwc, and KDE
backends, or Windows.Graphics.Capture; it is one dictation's context, never an
Annotate recording. Annotate captures keep their own audio sink and
transcription path. Meetings and the read-only local APIs likewise never use
the Console backend.

With Console selected, listener start does not require a local model and the
local engine starts parked; hotkey model preparation and reload stay out of
the remote path. The retained local `transcription` pair does not become
active or enter a new lifecycle. Choosing a local card selects it again and
saves Local before local work starts; a failed settings save leaves Console
selected and starts no local work. A missing Console model or login is an
explicit failure, never a silent fallback to local inference.

## Recovery and Shutdown

The card selection is pinned before capture, and accepted local or remote jobs
still drain in submission order. A requested screenshot that is empty,
unsupported, denied, timed out, or failed aborts the Console request instead of
sending audio without it; the approved backends fail closed with no portal or
full-screen fallback. Successful focused-window context is a memory-only JPEG
of at most 2 MiB with a 1280-pixel long edge; a backend still working after
the shared two-second finish wait is detached, so its late result is never
attached to a newer recording.

Listener shutdown stops Console work before joining its worker: Linux and
Windows shut the remote worker down before joining the single output worker,
and macOS does so before draining inference, so a network wait never holds
Quit. A cancelled queued job never runs; macOS also fails a submission that
races shutdown instead of starting a new worker.

## Settings and Control Surface

General's Console card persists only `remote_transcription.backend`,
`remote_transcription.console.provider_key`,
`remote_transcription.console.model_id`,
`remote_transcription.console.variant`,
`remote_transcription.include_screenshot`, and
`remote_transcription.include_clipboard` in the ordinary settings registry.
The backend records which General card is selected and defaults to Local; the
variant is empty for the model's Default; both context switches default to
off. Console tokens, device codes, login state, catalog data, and session JSON
are deliberately not settings keys or `/control` fields, and there is no CLI
free-form Console URL or API-key setting.
