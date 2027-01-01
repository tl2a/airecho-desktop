# AirEcho Privacy Policy

**Effective date: December 9, 2026**

This policy describes the official AirEcho application and its published source code. It
does not cover third-party forks, third-party software such as `croc`, operating
systems, file managers, or relay services; those have their own policies and practices.

## Summary

AirEcho has no user accounts, advertising, analytics, telemetry, or crash-reporting service.
It does not send usage information to the AirEcho maintainers. AirEcho does handle clipboard
content, files, and network information as needed to provide the features you enable or
explicitly use.

AirEcho is free and open-source software under GPL-3.0-or-later. That license concerns
software freedoms and distribution; it is not itself a privacy or security guarantee.

## Information AirEcho handles

- **Clipboard text:** While AirEcho is running, its clipboard watcher observes clipboard
  changes. When *Send Copied Text* and AirEcho are enabled, eligible copied text is sent to
  the receiving peer using `croc`. Copies marked private by supported password managers are
  skipped. Text received from another peer is copied to your system clipboard automatically.
- **Files:** Files are read when you choose them to send, including through an installed
  file-manager integration. Files received from another peer are written to the selected
  destination (by default `~/Downloads/AirEcho`).
- **Transfer settings:** The receive code, optional relay address and password, and optional
  sender address are held in memory while the app runs and passed to the `croc` process as
  needed. AirEcho does not provide an account or cloud settings service. The code and relay
  password are deliberately excluded from AirEcho's own logs; while a transfer runs, local
  processes with sufficient access may be able to inspect process environment or memory.
- **Network information:** Local discovery uses IPv4 multicast on the local network. Transfers
  use the local connection or relay mode you select; Public Relay mode uses croc's default
  public relay. Network peers and relay operators may observe connection metadata such as IP
  addresses, timing, and traffic volume. AirEcho does not operate these relays. Transport and
  encryption behavior is provided by `croc`, not by AirEcho; review
  [croc's documentation](https://github.com/schollz/croc) and the relay operator's policy.
- **Notifications:** AirEcho may show transfer status and file names in system notifications.
  Received text itself is not included in notifications. Your operating system controls
  notification display, lock-screen visibility, and any synchronization.
- **Diagnostics:** AirEcho may write operational messages to the terminal or operating-system
  logs. These can include transfer status, file names, destination paths, network addresses,
  or error details. `AIRECHO_DEBUG=1` enables additional croc diagnostic output. AirEcho
  deliberately avoids logging copied/received text, the transfer code, or relay password.
  Logs are stored or retained according to the operating system and how you launch AirEcho;
  they are not uploaded by AirEcho.
- **Integration files:** If you choose a file-manager integration, AirEcho installs a
  per-user integration so that selecting *Send with AirEcho* launches the app with the
  selected files. These files remain on your device until removed or the integration is
  uninstalled.

## Third parties

If `croc` isn't installed, AirEcho asks on first start to download it from its GitHub
releases page. It contacts GitHub again only when you choose *Update* in Advanced → *croc*.
GitHub then sees your IP address, as with any download.

AirEcho starts the `croc` program to transfer content. Depending on
your mode, transfer traffic goes directly over the local network, through a relay you
configure, or through croc's default public relay. AirEcho does not control how an external
relay operator handles connection data. Opening links, downloading releases, or filing an
issue also involves GitHub and your browser, under their respective policies.

AirEcho depends on operating-system clipboard, notification, and file-manager services.
Their data handling is governed by the platform and its settings.

## Your choices

- Turn off *Send Copied Text* or disable AirEcho to stop automatic clipboard sending.
- Use a receive code and relay you trust, and share the code only with intended peers.
- Choose whether to use Local, Own Relay, or Public Relay mode.
- Review notification, clipboard, and log settings provided by your operating system.
- Remove installed file-manager integrations if you no longer want them.

AirEcho does not retain a transfer history or upload received content to an AirEcho service.
Files you receive and text copied to your clipboard remain on your device until you or the
operating system remove them. Croc may use temporary local files while sending text; AirEcho
cleans these during normal operation, but a crash or force-quit can leave temporary files
until a later cleanup.

## Children

AirEcho is a general-purpose file and text transfer utility and does not knowingly collect
personal information from children.

## Changes and questions

Changes to this policy will be published in this repository. For privacy questions, use the
repository's [GitHub page](https://github.com/tl2a/airecho-desktop). GitHub issues are public;
do not include private information in an issue.
