#!/usr/bin/env bash
# Run inside the disposable Debian container. Each example owns a fresh cwd.
set -euo pipefail
export LC_ALL=C.UTF-8 HOME=/tmp/home PATH="/tmp/bin:$PATH"
mkdir -p "$HOME/.config/feh" /tmp/bin

trap 'echo "Failed in $PWD at line $LINENO: $BASH_COMMAND" >&2' ERR

workspace() {
    echo "Testing $1"
    mkdir "/tmp/$1"
    cd "/tmp/$1"
    cp "/examples/$1.yml" Netsukefile
    echo "$1.yml" >> /tmp/tested
}

# Compare the exact multiset of edges, independent of parallel completion order.
# These tiny, fresh workspaces never reach Ninja's log compaction threshold.
build() {
    local previous=0
    if [[ -e .ninja_log ]]; then previous=$(wc -l < .ninja_log); fi
    netsuke build
    printf '%s\n' "$@" | sed '/^$/d' | sort > expected
    awk -v previous="$previous" 'NR > previous && !/^#/ {print $4}' .ninja_log |
        sort > actual
    diff -u expected actual
}

echo hello-world/Netsukefile > /tmp/tested
mkdir /tmp/hello
cd /tmp/hello
cp /examples/hello-world/{input.txt,Netsukefile} .
build greeting.txt output.txt
diff -u <(tr '[:lower:]' '[:upper:]' <input.txt) output.txt
grep -Fx 'Hello from Netsuke!' greeting.txt
build
echo 'new message' > input.txt
build output.txt
grep -Fx 'NEW MESSAGE' output.txt

workspace basic_c
mkdir src
cat > src/main.c <<'C'
#include <stdio.h>
#include "utils.h"
int main(void) { printf("Result %d\n", value() + OFFSET); }
C
printf '#define OFFSET 1\nint value(void);\n' > src/utils.h
printf '#include "utils.h"\nint value(void) { return 10; }\n' > src/utils.c
build main.o utils.o app
./app | grep -Fx 'Result 11'
build
sed -i 's/10/20/' src/utils.c
build utils.o app
./app | grep -Fx 'Result 21'
sed -i 's/OFFSET 1/OFFSET 2/' src/utils.h
build main.o utils.o app
netsuke build run | grep -Fx 'Result 22'
netsuke build clean
[[ ! -e app && ! -e main.o && ! -e utils.o ]]

workspace website
mkdir pages
printf '%s\n\n%s\n' '% Example site' '# About us' > pages/about.md
echo '# Contact us' > pages/contact.md
build site site/{about,contact,index}.html
grep -F 'About us</h1>' site/about.html
grep -F 'Contact us</h1>' site/contact.html
grep -F 'About us</h1>' site/index.html
grep -F 'Contact us</h1>' site/index.html
build
sed -i 's/About us/About me/' pages/about.md
build site/{about,index}.html
grep -F 'About me</h1>' site/about.html
grep -F 'About me</h1>' site/index.html

# Compare all four channels, including transparent pixels that retain red RGB.
check_raster() {
    local image="build/raster/$1.png" size="$2" colour="$3"
    identify -format '%m %wx%h' "$image" | grep -Fx "PNG $size"
    magick -size "$size" "xc:$colour" -depth 8 rgba:expected.rgba
    magick "$image" -depth 8 rgba:actual.rgba
    cmp expected.rgba actual.rgba
}

workspace visual_design
mkdir -p design/svg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="8"><rect width="16" height="8" fill="red"/></svg>' > design/svg/hero.svg
sed 's/16/32/g; s/red/blue/' design/svg/hero.svg > design/svg/logo.svg
build build/raster build/raster/hero.png
check_raster hero 16x8 red
build
netsuke build build/raster/logo.png
check_raster logo 32x8 blue
sed -i 's/16/24/g; s/red/lime/' design/svg/hero.svg
build build/raster/hero.png
check_raster hero 24x8 lime
netsuke build clean
[[ ! -e build/raster ]]

workspace writing
mkdir chapters
echo 'Introduction marker' > chapters/introduction.md
echo 'Architecture marker' > chapters/architecture.md
build build build/{introduction,architecture}.tex build/book.pdf
grep -F 'This is XeTeX' build/book.log
pdftotext build/book.pdf book.txt
grep -F 'Introduction marker' book.txt
grep -F 'Architecture marker' book.txt
build
echo 'Updated marker' > chapters/introduction.md
build build/introduction.tex build/book.pdf
pdftotext build/book.pdf book.txt
grep -F 'Updated marker' book.txt
grep -F 'Architecture marker' book.txt

workspace photo_edit
mkdir raw_photos
cp /first.CR2 raw_photos/portrait.CR2
cp /second.CR2 raw_photos/landscape.CR2
# make-gallery is an example-local program with no Debian package.
cat > /tmp/bin/make-gallery <<'GALLERY'
#!/bin/sh
set -eu
for image in "$1"/*.jpg; do
    printf '<img src="%s">\n' "$(basename "$image")"
done
GALLERY
chmod +x /tmp/bin/make-gallery
build processed processed/{portrait,landscape}.jpg processed/gallery.html
# Check decoded pixels without parsing Darktable's embedded editing history.
identify -define 'profile:skip=*' -format '%m\n' processed/*.jpg > formats
diff -u <(printf 'JPEG\nJPEG\n') formats
printf '<img src="landscape.jpg">\n<img src="portrait.jpg">\n' > gallery
diff -u gallery processed/gallery.html
build processed/gallery.html
cp processed/portrait.jpg before.jpg
cp /second.CR2 raw_photos/portrait.CR2
build processed/portrait.jpg processed/gallery.html
diff -u gallery processed/gallery.html
original=$(identify -define 'profile:skip=*' -format '%#' before.jpg)
updated=$(identify -define 'profile:skip=*' -format '%#' processed/portrait.jpg)
landscape=$(identify -define 'profile:skip=*' -format '%#' processed/landscape.jpg)
[[ "$original" != "$updated" && "$updated" == "$landscape" ]]
# feh's default theme selects a non-interactive listing under the virtual display.
echo 'feh --list' > "$HOME/.config/feh/themes"
timeout 30 netsuke build preview > preview.log
grep -F 'processed/portrait.jpg' preview.log
grep -F 'processed/landscape.jpg' preview.log

# A new shipped example must bring its own fixture and assertions.
find /examples -type f \( -name Netsukefile -o -name '*.yml' -o -name '*.yaml' \) \
    -printf '%P\n' | sort > /tmp/shipped
sort /tmp/tested | diff -u /tmp/shipped -
