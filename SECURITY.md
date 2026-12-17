# Security policy

HeyMouse runs a background service that reads your mouse and can type keys and run commands on your behalf, so security problems matter. Thank you for reporting them carefully.

## Reporting a problem

Please don't open a public issue. Report it privately instead:

1. Open the [Security tab](https://github.com/SaurabhSonde/heymouse/security) of the repository.
2. Choose **Report a vulnerability** and fill in the form.

Include what the problem is, which version and distribution you saw it on, and how to reproduce it. A proof of concept helps.

You can expect a first reply within a week. Once the problem is confirmed, it's fixed in a new release, and you're credited in the release notes unless you'd rather not be.

## Supported versions

Only the newest release gets security fixes. HeyMouse is in beta, so please update before you report.

## What counts

Things like:

- A way for another user, a web page or a program without access to get HeyMouse to run commands or send key presses.
- Something in HeyMouse running as root, or the udev rule giving access to more than the signed-in user's own mouse and virtual input device.
- The GNOME Shell extension or the service leaking more than the focused app's id.
- A setting or file that a program without access can change.

A button that you set up yourself to run a command doing exactly that is how HeyMouse is meant to work, not a security problem.
