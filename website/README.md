# Web rilis MahiStudio

Situs statis ini memuat 18 paket desktop, gambar, checksum dan kanal pembaruan Windows, macOS dan Linux. Tautan relatif mendukung domain utama maupun subfolder. Sajikan hanya isi direktori hasil build.

## Membuka dan mengunggah situs

Untuk melihat hasil rilis di komputer ini, buka [halaman lokal](../dist/site/index.html). Berkas `website/index.html` mengarahkan ke halaman tersebut. Sumber yang berisi penanda terjemahan ada di `website/template.html`.

Paket unggahan terpisah untuk versi 0.1.5 terdiri dari `MahiStudio-web-0.1.5.zip` dan folder `download/`. Ekstrak ZIP lalu gabungkan isi folder `download/` ke folder bernama sama di hasil ekstraksi. Folder ini harus sejajar dengan `index.html`, `art/` dan `updates/`. Pertahankan berkas .sha256 yang ada di ZIP. Untuk sekali unggah, gunakan isi `dist/site/` atau ekstrak `dist/MahiStudio-web-0.1.5.tar.gz` yang berisi semuanya. Hindari mengunggah direktori proyek.

## Bahasa

Menu di kanan atas memakai 12 pilihan yang sama dengan aplikasi. Mode otomatis membaca [urutan preferensi browser](https://developer.mozilla.org/en-US/docs/Web/API/Navigator/languages). Varian regional memakai bahasa dasar yang tersedia, termasuk Portugis Brasil untuk pt dan Mandarin sederhana untuk zh. Jika tidak ada kecocokan, situs menggunakan Inggris. Pilihan manual tersimpan dalam `mahi.language` di penyimpanan lokal browser. Pilih entri pertama untuk kembali mengikuti browser. Jika penyimpanan diblokir, pilihan tetap aktif sampai halaman dimuat ulang. Tanpa JavaScript, halaman menggunakan teks Indonesia dan semua unduhan tersedia.

Katalog lokal di `website/locales/` dilengkapi istilah bersama dari `crates/mahistudio-desktop/locales/ui.txt`. Skrip build memeriksa urutan bahasa, kunci, kelengkapan kolom dan penanda nama OS. Antarmuka, keterangan gambar dan galeri ikon memakai bahasa pilihan. Gambar aplikasi tetap memakai bahasa saat tangkapan dibuat.

## Pemilihan paket

Saat halaman dibuka, tombol utama menampilkan paket yang cocok beserta jenis prosesor dan ukuran berkas. Hanya klik pengguna yang memulai unduhan. Tautan **Pilihan OS lain** dan tombol **Unduh** di navigasi membuka bagian [unduhan](../dist/site/index.html#instalasi).

| Sistem | Tombol utama | Pilihan lain |
| --- | --- | --- |
| Windows | Setup.exe untuk x86-64 atau ARM64 | ZIP portabel |
| macOS | DMG untuk Apple Silicon atau Intel | DMG Universal, ZIP untuk ketiga pilihan |
| Linux | AppImage untuk x86-64 atau ARM64 | DEB, paket Arch, tar.gz |

JavaScript membaca informasi perangkat di browser. Kode ini tidak menyimpan atau mengirim hasil deteksi. Jika tersedia, [User-Agent Client Hints](https://developer.mozilla.org/en-US/docs/Web/API/NavigatorUAData/getHighEntropyValues) dipakai untuk mengenali arsitektur. Sebagian browser membatasi informasi tersebut. Pada Mac dengan prosesor yang tidak diketahui, situs menawarkan Universal. Untuk Windows dan Linux tanpa informasi CPU yang memadai, pengguna memilih sendiri arsitekturnya. Ponsel dan perangkat yang tidak dikenali memperoleh daftar semua paket. Jika JavaScript dimatikan, semua tautan tetap ada dalam HTML.

## Membangun rilis

Gunakan Linux, Python 3.11+, OpenSSL 3 dan perangkat pengemasan yang dijelaskan di [panduan distribusi](../packaging/README.md). Siapkan 18 paket dari sumber tepercaya di satu direktori. Nomor versi mengacu pada `workspace.package.version` di Cargo.toml. Perbarui Cargo.lock dan naikkan versi untuk rilis baru.

Build membaca dua daftar SHA-256 di direktori rilis. Untuk membuatnya pertama kali setelah pengemasan, jalankan dari akar proyek dengan versi yang sesuai. Pertahankan daftar asli saat memverifikasi hasil salinan.

```bash
(
  cd dist
  v=0.1.5
  sha256sum MahiStudio-"$v"-linux-{x86_64,arm64}.tar.gz \
    MahiStudio-"$v"-windows-{x86_64,arm64}.zip \
    MahiStudio-"$v"-macos-{x86_64,arm64,universal}.zip > "SHA256SUMS-$v.txt"
  sha256sum MahiStudio-"$v"-windows-{x86_64,arm64}-Setup.exe \
    MahiStudio-"$v"-macos-{x86_64,arm64,universal}.dmg \
    MahiStudio-"$v"-linux-{x86_64,arm64}.{AppImage,deb} \
    mahistudio-"$v"-1-{x86_64,aarch64}.pkg.tar.zst > "SHA256SUMS-installers-$v.txt"
)
```

Untuk rilis yang sudah memiliki kedua daftar, langsung jalankan langkah ini. Pilih direktori tujuan yang belum ada.

```sh
MAHISTUDIO_RELEASE_NOTES="Perubahan versi ini" ./website/build.sh dist dist/site-baru
python3 website/preview.py dist/site-baru 8080
```

Skrip memverifikasi berkas, menyusun daftar unduhan dan ukuran, lalu menandatangani ketujuh kanal desktop. Jika sebuah paket hilang atau checksum tidak cocok, direktori tujuan tidak diterbitkan. Buka [pratinjau lokal](http://127.0.0.1:8080/) untuk menguji. Untuk menguji pembaruan, jalankan salinan paket Linux tar.gz yang lebih lama dan masukkan `http://127.0.0.1:8080/updates/` di Setelan → Pembaruan.

## Tanda tangan

`packaging/linux/sign-feed.sh` membaca kunci Ed25519 milik penerbit di `~/.config/mahistudio-release/release.pem` atau dari jalur yang ditetapkan dengan `MAHISTUDIO_SIGNING_KEY`. Kunci privat tidak boleh ikut repositori, paket, atau situs. Simpan cadangan terenkripsi terpisah. Kunci publik dalam `packaging/linux/release.pub` tertanam saat aplikasi dikompilasi. Penggantian kunci memerlukan distribusi ulang aplikasi tepercaya.

Linux memakai `updates/stable` (x86-64) dan `updates/stable-arm64`. Windows dan macOS memakai `updates/stable-{os}-{cpu}` dengan OS `windows` atau `macos` dan CPU `x86_64`, `arm64`, atau `universal` khusus macOS. Tiap kanal memiliki manifest `.json` dan tanda tangan Ed25519 `.sig`. Manifest mencantumkan versi, platform, ukuran dan SHA-256 tiga biner Linux atau ZIP resmi Windows dan macOS. Folder `download/` harus sejajar dengan `updates/`. Sajikan biner dan ZIP sebagai application/octet-stream tanpa redirect.

## Pengaturan server

Server pratinjau berjalan pada loopback dan menerapkan aturan dari `_headers`. Saat dihosting, gunakan layanan yang membaca format itu atau terapkan nilai yang sama pada konfigurasi server. HTML memuat [Content Security Policy](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CSP) untuk skrip, gambar dan CSS dari asal yang sama. Pembatasan penyematan melalui `frame-ancestors` memerlukan header HTTP. Pastikan MIME JavaScript, CSS, SVG dan gambar diatur dengan benar saat mengaktifkan `nosniff`. Gunakan `application/octet-stream` untuk berkas program dan izinkan unduhan semua format aplikasi. Server pratinjau hanya untuk pengembangan lokal.

## Situs produksi

[studio.mahicenter.cloud](https://studio.mahicenter.cloud/) dilayani oleh host virtual Nginx khusus melalui HTTPS. [Konfigurasi Nginx](deploy/studio.mahicenter.cloud.nginx) menggunakan direktori `/var/www/mahistudio/current`, sebuah tautan simbolis ke satu rilis di `/var/www/mahistudio/releases/`. Sertifikat dikelola Certbot dengan webroot `/var/www/acme` dan pemuatan ulang Nginx setelah perpanjangan. Biarkan jalur ACME tetap dapat diakses melalui HTTP.

Setelah memasang rilis, jalankan pemeriksaan berikut dari akar repositori dengan direktori hasil build yang sama.

```sh
python3 website/deploy/check-release.py dist/site
```

Pemeriksaan membandingkan aset utama, metadata pembaruan dan tanda tangan secara penuh. Untuk paket aplikasi dan biner Linux, pemeriksaan publik membandingkan tipe berkas, ukuran, dan 1 KiB pertama melalui HTTP Range. Tetap periksa SHA-256 berkas lengkap di server sebelum aktivasi.

Untuk rilis berikutnya, unggah ke direktori baru, verifikasi seluruh berkas dan ganti tautan `current` secara atomik. Simpan rilis sebelumnya untuk pemulihan. Jika mengubah konfigurasi, jalankan `nginx -t` sebelum memuat ulang Nginx.

## Pengemasan dan pembaruan

1. Sajikan hanya isi direktori hasil build melalui HTTPS. Pertahankan jalur relatif. Unggah direktori versi lebih dahulu, lalu aktifkan metadata dan tanda tangan bersama-sama. Hindari cache panjang untuk HTML, CSS, JavaScript dan metadata semua kanal. Sajikan paket di `download/` dengan nama berkas asli.
2. Aplikasi menyertakan `https://studio.mahicenter.cloud/updates/`. Pemasangan baru memeriksa pembaruan saat dibuka. Setelan → Pembaruan mengatur pilihan otomatis dan sumber alternatif. Kosongkan lalu simpan untuk kembali ke alamat bawaan.
3. Uji pada salinan paket lama dan cek bahwa aplikasi, CLI dan daemon sudah berganti versi. Di Linux TAR.GZ, perintah CLI dan daemon harus dijalankan dari folder `bin`. Daemon yang sedang berjalan memakai versi semula sampai selesai.
4. Pada Linux TAR.GZ, folder versi lama tetap disimpan untuk pemulihan manual. Tutup semua proses MahiStudio. Dari folder hasil ekstraksi, arahkan ulang `bin` ke versi sebelumnya, misalnya `ln -sfn versions/0.1.0 bin` setelah memastikan versi itu ada. Matikan pemeriksaan otomatis sebelum pemulihan. Mengganti biner tidak memulihkan isi basis data.

## Demo dan uji lokal

Halaman memakai HTML, CSS dan JavaScript lokal. Demo menjalankan contoh aritmetika di browser tanpa memanggil AI. Simulasi panggilan tim memakai rumus satu draf ditambah jumlah peninjau dan satu revisi per kelompok hingga delapan peninjau. Tema disimpan di localStorage. Tombol jeda dan preferensi pengurangan gerak perangkat mengatur animasi.

Untuk menguji folder hasil build, jalankan server lokal di atas. Jalankan skrip pengujian dari akar repositori dengan Node, Chromium dan modul playwright-core di NODE_PATH. Bila diperlukan, setel variabel CHROMIUM ke berkas biner browser. MAHI_CAPTURE dapat berisi direktori tujuan tangkapan layar.

    node website/tests.cjs http://127.0.0.1:8080/
    node website/workspace.test.cjs http://127.0.0.1:8080/
    cargo test -p mahistudio-desktop --bin mahistudio packaged_release -- --ignored

Uji galeri membandingkan sepuluh gambar yang benar-benar dirender. Uji ini juga memeriksa permintaan lambat, usapan, navigasi keyboard, tampilan besar dan pengurangan gerakan. [Pratinjau desktop](../docs/website-workspace.png) dan [pratinjau ponsel](../docs/website-workspace-mobile.png) memperlihatkan hasilnya.

Uji Rust memerlukan hasil build versi saat ini di `dist/site`. Uji ini memverifikasi tanda tangan, memeriksa hash, membuka ZIP menggunakan kode updater dan mencari URL resmi dalam tujuh biner desktop. Uji peluncuran native tetap diperlukan pada tiap sistem operasi.

Pengujian memeriksa 24 profil browser simulasi, 12 bahasa pada 13 lebar layar, pergantian bahasa, penyimpanan yang diblokir, navigasi keyboard, pilihan manual, akses tanpa JavaScript, 18 tautan paket beserta ukurannya dan dua kanal pembaruan. Skrip juga mengunduh contoh paket dan membandingkan SHA-256, serta menguji tema, demo, kalkulator tim, galeri aplikasi, preset dan ikon.

## Statistik unduhan dan kontak

Navigasi dan bagian [kontak](https://studio.mahicenter.cloud/#kontak) di `template.html` menautkan [repositori GitHub](https://github.com/Alstore01/MahiStudio). Di samping checksum, tautan GitHub Releases mengikuti versi paket yang ditampilkan. Bagian kontak juga memuat WhatsApp pengembang dan kanal resmi Telegram serta WhatsApp. Label dalam 12 bahasa ada di `locales/web.txt`.

Server menghitung transfer paket yang lengkap melalui `/download/`. Setiap unduhan ulang yang selesai ikut dihitung. Total ini menggambarkan transfer di situs, sehingga jumlah orang, instalasi dan unduhan di GitHub dapat berbeda. Permintaan HEAD, pemeriksaan otomatis yang dikenali, agen tanpa identitas, serta berkas lain diabaikan. Penyaringan bot bersifat perkiraan. Riwayat awal dibatasi berkas log yang tersedia dan ukuran paket yang dikenali. Log yang lama tidak cukup untuk menggabungkan potongan unduhan.

Nginx mencatat ukuran dan rentang byte. Setiap 15 detik, [penghitung](deploy/download_counter.py) melanjutkan pembacaan log dan menyatukan bagian transfer selama maksimal enam jam sejak bagian terakhir. Log Nginx tetap mengikuti rotasi server. Data untuk mencocokkan bagian memakai hash dengan kunci acak dari alamat, agen peramban dan nama paket. Simpan `/var/lib/mahistudio-downloads/` secara privat dan cadangkan terpisah dari situs. Berkas ini memuat total lintas versi dan posisi baca log. Pertahankan direktori itu saat memperbarui situs.

Di server Ubuntu dengan systemd dan nginx, gunakan pengguna sistem khusus dan jalankan perintah berikut satu kali dari akar repositori. Sesuaikan jalur log dan direktori rilis bila host berbeda.

```sh
getent passwd mahistudio-downloads >/dev/null || sudo useradd --system --user-group --home-dir /nonexistent --no-create-home --shell /usr/sbin/nologin mahistudio-downloads
sudo install -d -m 755 /usr/local/lib/mahistudio
sudo install -m 644 website/deploy/download_counter.py /usr/local/lib/mahistudio/
sudo install -m 644 website/deploy/mahistudio-downloads.service website/deploy/mahistudio-downloads.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl start mahistudio-downloads.service
sudo -u www-data cat /run/mahistudio-downloads/public.json
sudo systemctl enable --now mahistudio-downloads.timer
```

Gunakan bagian `log_format`, `access_log`, CSP dan alias `/download-stats.json` pada contoh konfigurasi Nginx. Periksa dengan `sudo nginx -t` sebelum memuat ulang. Hanya total, rincian per sistem dan nama berkas yang disajikan secara publik. Selama tab aktif, halaman memuat ulang data setiap 30 detik. Salinan statis tanpa data yang valid menyembunyikan penghitung dan tetap menyediakan tautan unduhan.

```sh
python3 -m unittest discover -s website/deploy -p 'test_*.py'
node website/stats.test.cjs http://127.0.0.1:8080/
node website/stats.test.cjs https://studio.mahicenter.cloud/
```

## GitHub Releases

Simpan daftar SHA-256 dalam `releases/<versi>/` dan pastikan 18 paket sudah tayang di situs. Setelah pemeriksaan, dorong tag `v<versi>` untuk menjalankan [alur rilis](../.github/workflows/release.yml). Alur memeriksa semua paket terhadap daftar dalam commit yang diberi tag, lalu mengunggah paket dan daftar checksum ke GitHub Releases. Identitas unduhan alur ini dikecualikan dari statistik. Biner dan kunci privat harus tetap di luar riwayat Git.
