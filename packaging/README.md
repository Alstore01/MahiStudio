# Pemasangan MahiStudio 0.1.5

Build pratinjau memakai profil Cargo dev dengan simbol dipangkas. Pilih x86-64 untuk PC Intel dan AMD, atau ARM64 untuk perangkat ARM 64-bit. Setiap paket mencakup GUI, CLI dan daemon. Tidak ada akun, kunci atau data riwayat pengguna dalam berkas distribusi.

## Pilih satu format

| OS | Paket | Cara memasang atau membuka |
| --- | --- | --- |
| Windows | `-Setup.exe` | Jalankan installer yang sesuai CPU. Pilih bahasa pemasangan, lalu buka MahiStudio dari menu Start. |
| macOS | `.dmg` | Buka disk image, seret MahiStudio.app ke Applications, lalu keluarkan disk image. Universal memuat versi Intel dan Apple Silicon. |
| Arch Linux | `.pkg.tar.zst` | Di folder dist jalankan `sudo pacman -U ./mahistudio-0.1.5-1-x86_64.pkg.tar.zst`. Gunakan akhiran `aarch64.pkg.tar.zst` untuk Arch Linux ARM. |
| Debian atau Ubuntu | `.deb` | Di folder dist jalankan `sudo apt install ./MahiStudio-0.1.5-linux-x86_64.deb`. Ganti `x86_64` dengan `arm64` untuk perangkat ARM64. |
| Linux portabel | `.AppImage` | Izinkan eksekusi lalu buka berkas AppImage. Aplikasi tetap membutuhkan pustaka sistem Linux yang tercantum di bawah. |

Installer Windows memasang versi native sesuai arsitektur yang dipilih ke `%LOCALAPPDATA%\Programs\MahiStudio`. Wizard NSIS memakai mesin instalasi x86 dan memeriksa CPU sebelum memasang biner x64 atau ARM64. Hapus aplikasi melalui menu aplikasi terpasang di Windows. Uninstaller hanya menghapus berkas program dan pintasan. Data pengguna tetap tersimpan.

Jika FUSE tidak tersedia, jalankan AppImage dengan mode ekstraksi sementara. Perintah berikut untuk Linux x86-64.

```sh
chmod +x ./MahiStudio-0.1.5-linux-x86_64.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 ./MahiStudio-0.1.5-linux-x86_64.AppImage
```

## Alternatif arsip portabel

| OS | Paket | Cara membuka |
| --- | --- | --- |
| Windows | ZIP x86-64 atau ARM64 | Ekstrak ketiga program bersama dan buka MahiStudio.exe. Gunakan mstudio.exe untuk terminal. |
| macOS | ZIP Intel, Apple Silicon atau Universal | Ekstrak lalu pindahkan MahiStudio.app ke Applications. Target minimum macOS 12. |
| Linux | tar.gz x86-64 atau ARM64 | Pertahankan tautan bin saat mengekstrak dan jalankan ./MahiStudio. |

Windows belum ditandatangani dengan sertifikat penerbit. Paket Mac menggunakan tanda tangan ad hoc, tanpa Apple Developer ID dan notarisasi. Sistem operasi dapat memblokir aplikasi. Gunakan perangkat uji untuk mengevaluasi pratinjau ini.

Kedua build Linux menargetkan lingkungan Debian 12 dengan glibc, libgcc, zlib, OpenSSL 3 dan D-Bus. Antarmuka memerlukan X11 atau Wayland dan font yang mendukung bahasa pilihan. Penyimpanan kredensial memerlukan layanan Secret Service yang aktif di Linux. Perintah proyek dalam sandbox membutuhkan bubblewrap dan hanya tersedia di Linux. Windows menggunakan Credential Manager dan macOS menggunakan Keychain. Untuk video latar, pasang FFmpeg.

Pembaruan otomatis aktif pada pemasangan baru Windows (Setup dan ZIP), macOS (MahiStudio.app dari DMG atau ZIP) dan Linux TAR.GZ. Gunakan folder yang bisa ditulis. Aplikasi memakai `https://studio.mahicenter.cloud/updates/` dan memeriksa tanda tangan rilis sebelum memasang. Lihat Setelan → Pembaruan untuk mematikan atau memeriksa manual. Untuk versi Windows dan macOS sebelumnya, pasang 0.1.5 sekali secara manual. Perbarui .deb dan paket Arch dengan pengelola paket masing-masing. Untuk AppImage, ganti berkasnya.

## Pemeriksaan berkas

Untuk 11 berkas pemasangan dan AppImage, gunakan [SHA256SUMS-installers-0.1.5.txt](../dist/SHA256SUMS-installers-0.1.5.txt). Jika Anda memiliki semua berkas tersebut, jalankan `sha256sum -c SHA256SUMS-installers-0.1.5.txt` dari dist.

Untuk arsip ZIP dan tar.gz dari folder dist, cocokkan nilai SHA-256 dengan `SHA256SUMS-0.1.5.txt`. Pada Linux jalankan `sha256sum -c SHA256SUMS-0.1.5.txt` jika semua arsip ada. Untuk satu arsip gunakan berkas .sha256 pendamping. Gunakan `shasum -a 256 NAMA_BERKAS` di macOS atau `Get-FileHash NAMA_BERKAS -Algorithm SHA256` di PowerShell.

## Pengemasan dari biner yang sudah dikompilasi

`portable.py` menggunakan Python 3.11+, llvm-strip dan, untuk Mac, llvm-lipo serta rcodesign. Aplikasi tetap ditulis dalam Rust. Jalankan pada sistem POSIX dari akar repositori. Target Rust mengikuti pola berikut.

| Paket | Target |
| --- | --- |
| Linux | x86_64-unknown-linux-gnu, aarch64-unknown-linux-gnu |
| Windows | x86_64-pc-windows-gnullvm, aarch64-pc-windows-gnullvm |
| Mac | x86_64-apple-darwin, aarch64-apple-darwin |

Bangun setiap target dengan `cargo build --workspace --locked --bins --target TARGET` menggunakan toolchain dan pustaka native yang sesuai. Simpan keluaran di `target/TARGET/debug`, atau tentukan direktori induk melalui `--target`. Untuk rilis teroptimasi gunakan `--release` saat kompilasi dan `--profile release` saat mengemas.

```sh
python3 packaging/portable.py linux
python3 packaging/portable.py windows
python3 packaging/portable.py macos
```

Gunakan `--arch arm64` atau `--arch x86_64` untuk memilih satu target. Mode `--arch universal` membutuhkan kedua build macOS. Skrip menolak kombinasi arsitektur yang salah, memeriksa kembali isi arsip dan menulis SHA-256 untuk setiap paket.

Katalog bahasa tersimpan di `crates/mahistudio-desktop/locales/ui.txt`. Urutan kolom mengikuti `LANGUAGES` di `src/i18n.rs`. Baris dua kolom menyediakan teks Indonesia dan Inggris. Gunakan seluruh kolom untuk terjemahan lengkap. Isi percakapan dan nama proyek tidak dikirim ke layanan penerjemah.


## Membuat format pemasangan

Jalankan dari akar proyek setelah membuat arsip portabel. Untuk Windows, ekstrak ZIP ke dist dengan nama folder asli lalu jalankan NSIS 3. Untuk macOS siapkan mkfs.hfsplus, fsck.hfsplus, hfsplus dan dmg dari hfsprogs dan libdmg-hfsplus. Untuk paket Linux gunakan dpkg-deb, squashfs-tools dan AppImage type2-runtime. Skrip memeriksa kedua hash runtime sebelum pengemasan.

```sh
makensis -DVER=0.1.5 -DCPU=x86_64 packaging/windows.nsi
makensis -DVER=0.1.5 -DCPU=arm64 packaging/windows.nsi
packaging/disk-image.sh universal
packaging/disk-image.sh x86_64
packaging/disk-image.sh arm64
packaging/linux/installers.sh x86_64 "$RUNTIME_DIR"
packaging/linux/installers.sh arm64 "$RUNTIME_DIR"
```

Untuk Arch, salin `packaging/linux/PKGBUILD` dan arsip tar.gz untuk CPU yang dituju ke direktori kerja terpisah. Jalankan `makepkg` di arsitektur tersebut. Sesuaikan hash PKGBUILD setelah setiap pembuatan ulang arsip.
