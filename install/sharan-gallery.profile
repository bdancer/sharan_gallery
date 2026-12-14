# Goes to /etc/sailjail/permissions: what the app needs besides the permissions in its .desktop file.

# Favorites, albums and small pictures: Sharan Camera and Sharan Gallery share them.
mkdir ${HOME}/.local/share/gallery
whitelist ${HOME}/.local/share/gallery
mkdir ${HOME}/.cache/gallery
whitelist ${HOME}/.cache/gallery

# Edit opens the photo in the phone's own gallery.
dbus-user.call com.jolla.gallery=com.jolla.gallery.ui.editFile@/com/jolla/gallery/ui

# The photos turn with the phone.
include /etc/sailjail/permissions/Sensors.permission
