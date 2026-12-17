#!/bin/sh
# Before HeyMouse is removed. deb passes "remove" or "upgrade"; rpm passes
# 0 when the package goes away and 1 when it's upgraded. Only a real
# removal takes the extension away, since the package manager doesn't
# track the copy setup-extension made.
case "${1:-}" in
    remove|0) /usr/lib/heymouse/setup-extension remove >/dev/null 2>&1 || true ;;
esac
exit 0
