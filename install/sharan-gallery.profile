# Goes to /etc/sailjail/permissions: what the app needs besides the permissions in its .desktop file.

# Favorites, albums, edits and small pictures: Sharan Camera and Sharan Gallery share them.
mkdir ${HOME}/.local/share/gallery
whitelist ${HOME}/.local/share/gallery
mkdir ${HOME}/.cache/gallery
whitelist ${HOME}/.cache/gallery

# The photos turn with the phone.
include /etc/sailjail/permissions/Sensors.permission
