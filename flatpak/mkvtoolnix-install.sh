#!/bin/sh
# MKVToolNix iz zvaničnog AppImage-a: samo komandni alati + biblioteke koje im trebaju (bez Qt GUI-ja).
set -e
APPIMAGE="$1"
chmod +x "$APPIMAGE"
"./$APPIMAGE" --appimage-extract >/dev/null
U="$PWD/squashfs-root/usr"
mkdir -p /app/lib/mkvtoolnix/bin /app/bin
for b in mkvmerge mkvinfo mkvextract mkvpropedit; do
    install -Dm755 "$U/bin/$b" "/app/lib/mkvtoolnix/bin/$b"
    LD_LIBRARY_PATH="$U/lib" ldd "$U/bin/$b" | awk '/squashfs-root/ {print $3}' >> libs.txt
    printf '#!/bin/sh\nexport LD_LIBRARY_PATH=/app/lib/mkvtoolnix${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}\nexec /app/lib/mkvtoolnix/bin/%s "$@"\n' "$b" > "/app/bin/$b"
    chmod 755 "/app/bin/$b"
done
sort -u libs.txt | xargs -I{} cp -L {} /app/lib/mkvtoolnix/
