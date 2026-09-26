app-title = REAPER Accessible Installation & Update Tool
app-short-name = FRABBIT

common-yes = yes
common-no = no

action-install = Will be installed
action-update = Update available
action-keep = No update available
action-available = Available to install
action-reinstall = Reinstall

package-reaper = REAPER
package-osara = OSARA
package-sws = SWS Extension
package-reapack = ReaPack
package-reakontrol = ReaKontrol
package-jaws-scripts = Snowman's JAWS Scripts for REAPER
package-ffmpeg = FFmpeg for Improved Video Support
package-surge-xt = Surge XT
package-syntherceptor = Syntherceptor

package-reaper-description = REAPER is the digital audio workstation that everything else here builds on. FRABBIT can install or update REAPER for you.
package-osara-description = OSARA is the open source accessibility extension that makes REAPER usable with screen readers. NVDA, JAWS and Narrator on Windows, VoiceOver on macOS are all widely adopted, some other Windows screen readers might also work. Install OSARA if you rely on a screen reader to use REAPER.
package-sws-description = The SWS Extension is a long-running community-authored pack of extra actions, scripts, and helpers that extend REAPER's features. For the most accessible REAPER setup, whether you're on Windows or Mac, you should install SWS alongside OSARA.
package-reapack-description = ReaPack is an open source package manager. It can be used to search, install, track and update third-party scripts and extensions from inside REAPER itself. Install this if you want to use scripts shared by the REAPER community.
package-reakontrol-description = ReaKontrol provides open source integration for Native Instruments Komplete Kontrol keyboards. Install this if you have an S series MK2, A series, M-32 or Kontrol MK3 keyboard.
package-jaws-scripts-description = Snowman's scripts improve how JAWS handles various windows throughout REAPER, as well as offering extended Braille support and many other features. Note that these scripts are intended to be used alongside OSARA, they're not an alternative to it. For optimal accessibility with JAWS, you should install both.
package-ffmpeg-description = FFmpeg's shared runtime libraries enable REAPER's video decoder to import and play back common video and audio formats. FRABBIT installs the BtbN GPL-shared build's bin folder into UserPlugins; the patch level isn't recoverable from the DLL filenames alone, so externally-installed FFmpegs are reported with a `<major>.0.0` placeholder.
package-syntherceptor-description = Syntherceptor is a SAPI 5 voice that speaks through NVDA, so applications relying on SAPI 5 — such as Komplete Kontrol and Surge XT — use your NVDA voice and settings instead of a separate system voice. It also stops two voices from talking at once and lets you silence speech from the keyboard. FRABBIT runs the vendor installer for you; administrator approval is required. Standard REAPER installations only: the voice installs system-wide, outside any portable REAPER folder.
package-surge-xt-description = Surge XT is a free, open-source hybrid synthesizer. FRABBIT runs the vendor installer for you — it lays down the VST3, CLAP, AU (macOS only), and standalone formats system-wide so REAPER and other DAWs can load Surge XT. Tracks the rolling nightly channel because the most recent stable release (1.3.4) is from August 2024 and the project effectively ships through nightlies now. Standard REAPER installations only: the factory data lives outside any portable REAPER folder.

# $reason is one of the localized "wizard-package-row-unavailable-*" strings
wizard-package-row-unavailable-suffix = (not available: { $reason })
wizard-package-row-unavailable-portable = portable REAPER target

detect-installed = Installed
detect-not-installed = Not installed
detect-version-unknown = Unknown version
detect-source-receipt = FRABBIT receipt
detect-source-files = UserPlugins file presence
detect-source-reapack-registry = ReaPack registry

# $package is the localized package display name.
status-package-installed = { $package } installed

wizard-step-target = Target
wizard-step-version-check = Version check
wizard-step-packages = Packages
wizard-step-review = Review
wizard-step-progress = Progress
wizard-step-done = Done

wizard-button-back = Back
wizard-button-back-mnemonic = B
wizard-button-next = Next
wizard-button-next-mnemonic = N
wizard-button-install = Install
wizard-button-install-mnemonic = I
wizard-button-close = Close
wizard-button-close-mnemonic = C

wizard-target-heading = Choose a task
wizard-target-language-label = Language
wizard-target-language-restart-note = Changing the language restarts FRABBIT so the new language can take effect.
wizard-locale-name-fr-FR = French (France)
wizard-locale-name-en-US = English (United States)
wizard-target-choice-label = Installation Path
wizard-target-details-label = Target details
wizard-target-empty = No REAPER installation target is selected.
wizard-target-portable-choice = Make or update a portable version of REAPER
wizard-target-portable-folder-label = Portable folder
wizard-target-portable-folder-message = Choose a portable REAPER folder if you already have one, or an empty folder if making a new portable version.
wizard-target-portable-folder-browse-label = Browse…
wizard-target-portable-pending-details = Use the Browse button to set the location of an existing portable version if you have one, or to choose an empty folder if you want to make a new portable version of REAPER.
wizard-target-custom-portable-label = Portable REAPER folder
wizard-target-custom-portable-app-path-label = REAPER application path
wizard-target-custom-portable-path-label = Portable resource path
wizard-target-custom-portable-version-label = REAPER version
wizard-target-custom-portable-writable-label = Writable
wizard-target-custom-portable-note = FRABBIT will create the REAPER resource path here if it is missing.

# $version is the REAPER version or an unknown-version label and $path is the resource path.
wizard-target-row = REAPER { $version } in { $path }
wizard-target-row-not-installed = REAPER — not installed (will be installed in { $path })
wizard-target-row-unknown-version = REAPER (version undetermined) in { $path }

# $app_path is the REAPER application path, $path is the REAPER resource path,
# $version is the REAPER version or an unknown-version label, and $writable is yes/no.
wizard-target-details = REAPER installation path: { $app_path }
    Version: { $version }
    Resource path: { $path }
    Writable: { $writable }

wizard-packages-heading = Choose packages
wizard-packages-list-label = Packages to install or to update
wizard-packages-tree-group-label = Packages
wizard-configuration-tree-group-label = Configuration
# $package is the localized package name the configuration step depends on.
wizard-configuration-row-unavailable = Unavailable: requires { $package } to be installed.
wizard-configuration-row-already-applied = Already applied on this REAPER target.
# $reason is one of the "wizard-configuration-row-status-*" strings below.
wizard-configuration-row-summary-suffix = ({ $reason })
# $package is the localized name of the dependency package.
wizard-configuration-row-status-requires = requires { $package }
wizard-configuration-row-status-already-applied = already applied
config-reapack-reaper-accessibility-name = Add the ReaperAccessible ReaPack repository
config-reapack-reaper-accessibility-description = Adds the ReaperAccessible ReaPack repository. Once added, go to the Extensions menu, ReaPack, Browse Packages to get extra accessible scripts and plug-ins.
config-reapack-curated-defaults-name = Keep ReaPack from installing unwanted repositories


wizard-version-check-heading = Checking latest versions
wizard-version-check-status-pending = Preparing latest-version check…
# $package is the localized package display name.
wizard-version-check-status-checking = Checking { $package }…
wizard-version-check-note-unavailable = { $package }: its latest version couldn't be checked (its server is temporarily unreachable). Every other product can still be installed.
# $error_count is the number of failed checks.
wizard-version-check-status-error = { $error_count } version check(s) failed. Use Back to try a different target, or close FRABBIT.
wizard-version-check-progress-label = Progress
wizard-version-check-error-heading = Failed checks
# $package is the localized package display name; $message is the failure message.
wizard-version-check-error-line = { $package }: { $message }
wizard-package-details-label = Package details
wizard-packages-keymap-heading = KeyMaps
wizard-packages-keymap-replace-label = KeyMaps
wizard-packages-keymap-unavailable-note = Select OSARA to configure its key map behavior.
wizard-packages-keymap-preserve-note = For advanced users: your current key map will be preserved. FRABBIT won't touch reaper-kb.ini, you will need to manage staying up to date with the latest KeyMaps additions manually.
wizard-packages-keymap-replace-note = FRABBIT will backup a copy of your current reaper-kb.ini file, then replace it with the selected KeyMap.
wizard-package-details-handling-prefix = Handling
wizard-package-handling-automatic = FRABBIT can install this package directly.
wizard-package-handling-unattended = FRABBIT can install this package unattended, including launching its installer when required.
wizard-package-handling-planned = FRABBIT is designed to run this package's installer or setup routine itself and finish the installation unattended, but this build still reports the steps instead of executing them.
wizard-package-handling-manual = FRABBIT will download this package and report the manual steps after the run.
wizard-package-handling-unavailable = This package is not available for the selected platform or architecture.

# $package is the localized package display name, $action is the localized planned action, $installed is the installed version or unknown, and $available is the available version or unknown.
wizard-package-row = { $package }: { $action }. You have { $installed }. Latest is { $available }
# Shown when the installed version already matches the latest, so there is no
# "you have X, latest is Y" to compare — the user is re-staging the same version.
wizard-package-row-reinstall = { $package }: { $action } (version { $version })

wizard-review-heading = Review your choices before confirmation
wizard-review-target-prefix = Target
wizard-review-package-heading = Selected packages
wizard-review-keymap-heading = KeyMaps
wizard-review-keymap-preserve = No KeyMap will be installed. Your current key map will be preserved.
wizard-review-keymap-replace = The selected KeyMap will be installed. Your current key map will be backed up before replacement.
wizard-review-keymap-replace-named = The { $name } KeyMap will be installed. Your current keymap will be backed up to the KeyMaps folder.
wizard-review-notes-heading = Notes
wizard-review-preflight-prefix = Cannot install yet

# $path is the selected REAPER resource path.
wizard-review-target = Target: { $path }
wizard-review-no-target = No target selected.
wizard-review-no-package = No package selected.
wizard-review-keymap-only = No package selected. Only the KeyMap will be applied.

# $package is the localized package display name and $action is the localized planned action.
wizard-review-package = { $package }: { $action }

wizard-progress-heading = Installation progress
wizard-progress-status-idle = Ready to install.
wizard-progress-status-running = Installing selected packages. This might take a few minutes.
wizard-progress-details-label = Progress details
wizard-progress-details-idle = No installation is running.
wizard-progress-details-starting = Starting setup operation.
wizard-progress-details-cache-prefix = Cache

# $package is the localized package display name.
wizard-progress-status-downloading = Downloading { $package }…
# $downloaded and $total are human-readable byte counts.
wizard-progress-status-downloading-with-bytes = Downloading { $package }… { $downloaded } / { $total }
wizard-progress-status-installing = Installing { $package }…
# $step is the localized configuration step name.
wizard-progress-status-configuring = Applying configuration step: { $step }

wizard-progress-log-download-started = Downloading { $package }…
wizard-progress-log-download-completed = Downloaded { $package }.
wizard-progress-log-install-started = Installing { $package }…
wizard-progress-log-install-completed = Installed { $package }.
wizard-progress-log-configuration-started = Applying { $step }…
wizard-progress-log-configuration-completed = Applied { $step }.

wizard-done-heading = Done
wizard-done-status-idle = No installation has been run from this window yet.
wizard-done-status-success = FRABBIT finished working its magic! Review the details below.
wizard-done-status-error = Installation failed. Review the error below.
wizard-done-status-no-packages = No package was selected for installation or update.
wizard-done-show-details = Show details
wizard-done-launch-reaper = Open REAPER and close FRABBIT
wizard-done-launch-reaper-mnemonic = O
wizard-done-open-resource = Open resource folder (only for advanced manual maintenance)
wizard-done-open-resource-mnemonic = R
wizard-done-no-reaper-app = No launchable REAPER application is known for this target.
wizard-done-launch-reaper-error-prefix = REAPER could not be launched
wizard-done-open-resource-error-prefix = Resource folder could not be opened
wizard-done-self-update-error-prefix = FRABBIT self-update failed
wizard-self-update-status-checking = Checking for FRABBIT updates…

# $current is the running FRABBIT version, $latest is the version offered by the release manifest, $channel is the release channel id.
self-update-status-update-available = FRABBIT update available: { $current } → { $latest } (channel { $channel }). Relaunch FRABBIT to be re-prompted.
self-update-status-up-to-date = FRABBIT is up to date (current { $current }, channel { $channel }).

# Startup update dialog. $latest is the new version, $error the failure message.
self-update-dialog-title = FRABBIT update
self-update-dialog-body = A new version of FRABBIT ({ $latest }) is available. Do you want to download and install it now? FRABBIT will restart automatically.
self-update-not-writable-body = Automatic update isn't possible from this location (read-only folder). Do you want to open the download page to install the new version manually?
self-update-install-failed = The update could not be installed: { $error }. FRABBIT will keep running on the current version.
self-update-relaunch-failed = The update was installed. Please close and reopen FRABBIT to use the new version.

wizard-summary-target = Target: { $path }
wizard-summary-portable = Portable target: { $value }
wizard-summary-dry-run = Dry run: { $value }
wizard-summary-packages-selected = Packages selected: { $packages }
wizard-summary-cache = Cache: { $path }
wizard-summary-planned-app = Planned app path: { $path }
wizard-summary-error = Error: { $message }

# Install-failure messages. They feed the { $message } of
# "wizard-summary-error" when FRABBIT knows exactly which failure occurred;
# otherwise the error's technical text is used as-is.
error-elevation-cancelled-macos = Administrator authorization was declined or cancelled, so the packages that need administrator rights were not installed. Re-run the installation and enter your administrator password when macOS asks for it. See the per-package details for exactly what was and wasn't installed.
error-elevation-cancelled-windows = The administrator approval prompt was declined or cancelled, so the packages that need administrator rights were not installed. Re-run and approve the prompt, or pick a portable REAPER target, which needs no elevation. See the per-package details for exactly what was and wasn't installed.
# $code is the installer's exit code, or "error-exit-code-unknown".
error-pkg-installer-failed = The macOS installer stopped on an error (code { $code }). The installation may be incomplete. The report saved under the FRABBIT/logs folder has the details.
# $destination is the install folder, for example /Applications.
error-app-bundle-install-failed = The application could not be installed into { $destination }. Check that you can write to that folder and that no existing copy is locked, then re-run the installation.
error-exit-code-unknown = unknown
wizard-summary-resource-items-created = Resource items created: { $count }
wizard-summary-packages-installed-or-checked = Packages installed or checked: { $count }
wizard-summary-packages-current = Packages already current: { $count }
wizard-summary-packages-manual = Packages requiring manual attention: { $count }
wizard-summary-packages-failed = Packages that failed to install: { $count }
wizard-summary-backup-files-created = Backup files created: { $count }
wizard-summary-backup-file = Backup file: { $path }
wizard-summary-receipt-backup = Receipt backup: { $path }
wizard-summary-backup-manifest = Backup manifest: { $path }
wizard-summary-package-message = { $package }: { $message }
# $action is one of the localized "action-*" labels.
wizard-summary-package-plan-action =   Plan action: { $action }
# $status is one of the localized "status-*" labels.
wizard-summary-package-status =   Status: { $status }
# $version is the version FRABBIT just installed.
wizard-summary-package-installed-version =   Installed version: { $version }
# $architecture is the detected REAPER architecture.
wizard-summary-architecture = Architecture: { $architecture }
status-installed-or-checked = Installed or checked
status-planned-unattended = Planned unattended
status-deferred-unattended = Deferred unattended
status-skipped-current = Skipped (already current)
status-failed = Failed — not installed

package-status-extension-binary-installed = Single extension binary handled by FRABBIT installer.
# $installed is the on-disk version; $available is the latest upstream version.
package-status-skipped-current = Installed version { $installed } is current or newer than available version { $available }.
package-status-elevation-declined = The administrator approval prompt (UAC) was cancelled or declined, so this package was not installed. Re-run and approve the prompt, or pick a portable REAPER target, which needs no elevation.
# $detail is the technical error description.
package-status-install-failed = Installation failed: { $detail }
# $automation is one of the "package-automation-*" labels.
package-status-dry-run-would-run-unattended = Dry run: FRABBIT would download and run this { $automation } unattended.
package-status-deferred-unattended-staged = This build has not implemented the planned unattended { $automation } execution path yet. FRABBIT staged the artifact in the cache but did not run it.
package-status-deferred-unattended-not-staged = This build has not implemented the planned unattended { $automation } execution path yet. FRABBIT did not download or run the artifact.
package-status-unattended-installed = FRABBIT ran the upstream installer unattended, verified the expected target paths, and updated the FRABBIT receipt.
package-status-osara-unattended-keymap-backed-up = FRABBIT ran the upstream installer unattended, backed up reaper-kb.ini, applied the OSARA key map replacement, and updated the FRABBIT receipt.
package-status-osara-unattended-keymap-replaced = FRABBIT ran the upstream installer unattended, applied the OSARA key map replacement, and updated the FRABBIT receipt.

package-automation-installer = vendor installer
package-automation-archive = archive extraction
package-automation-disk-image = disk image install
package-automation-extension-binary = direct file install

# $name is the human-readable remote name; $url is the index XML URL.
config-message-reapack-remote-already-present = ReaPack remote { $name } ({ $url }) is already configured in reapack.ini.
config-message-reapack-remote-added = Added ReaPack remote { $name } ({ $url }) to reapack.ini.
config-message-reapack-remote-created-file = Created reapack.ini with ReaPack remote { $name } ({ $url }).
config-message-reapack-remote-renamed = Corrected the ReaPack remote name for ({ $url }) to { $name } in reapack.ini (ReaPack uses it as the scripts folder name).
config-message-reapack-remote-dry-run = Would add ReaPack remote { $name } ({ $url }) to reapack.ini.
config-message-reapack-defaults-curated = Configured ReaPack to skip its default repositories, so synchronizing won't pull in thousands of unwanted scripts, and turned on "Install new packages when synchronizing", so the ReaperAccessible scripts install and stay complete on every synchronize.
config-message-reapack-defaults-left-existing = ReaPack already had its own configuration, so FRABBIT left it completely untouched: none of your repositories were removed and no setting was changed.
config-message-reapack-defaults-dry-run = Would configure ReaPack to skip its default repositories and turn on "Install new packages when synchronizing".
# $step is the configuration step id.
config-message-skipped = Configuration step { $step } was not selected.
# $step is the configuration step id; $dependency is the dependency package id.
config-message-skipped-dependency-missing = Configuration step { $step } skipped because its dependency package { $dependency } was not installed and is not part of this plan.
config-message-applied-no-op = Configuration step applied without changes.

wizard-summary-configuration-message = { $step }: { $message }
wizard-summary-configuration-status =   Status: { $status }

config-status-applied = Applied
config-status-skipped = Skipped
config-status-skipped-dependency-missing = Skipped (dependency missing)
config-status-dry-run = Dry run
wizard-summary-planned-execution-title = Planned unattended execution:
wizard-summary-planned-execution-runner =   Runner: { $runner }
wizard-summary-planned-execution-artifact =   Artifact: { $artifact }
wizard-summary-planned-execution-program =   Program: { $program }
wizard-summary-planned-execution-arguments =   Arguments: { $arguments }
wizard-summary-planned-execution-working-directory =   Working directory: { $path }
wizard-summary-planned-execution-verify =   Verify: { $path }
wizard-summary-manual-title = { $title }:
wizard-summary-manual-step =   { $step }
wizard-summary-manual-note =   Note: { $note }
wizard-summary-keymap-installed = KeyMap installed: { $name }. The previous keymap was backed up in the KeyMaps folder.
wizard-summary-status-finished-keymap-only = Finished. KeyMap { $name } applied.
wizard-summary-status-finished-with-keymap = Finished. { $installed } package item(s) installed or checked and KeyMap { $name } applied; { $manual } require manual attention.
wizard-summary-status-finished = Finished. { $installed } package item(s) installed or checked; { $manual } require manual attention.
wizard-summary-status-finished-with-failures = Finished with errors: { $failed } package(s) were NOT installed, { $installed } installed or checked. See the per-package details below.

wizard-planned-runner-launch-installer = Launch installer executable
wizard-planned-runner-extract-archive = Extract archive and run contained installer
wizard-planned-runner-extract-archive-copy-osara = Extract archive and copy OSARA installer assets
wizard-planned-runner-mount-disk-image = Mount disk image and run contained installer
wizard-planned-runner-mount-disk-image-copy-app = Mount disk image and copy contained app bundle
wizard-planned-runner-mount-disk-image-run-pkg = Mount disk image and run contained pkg installer
