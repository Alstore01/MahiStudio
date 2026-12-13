# MahiStudio untuk Linux

## Menjalankan isi arsip

Ekstrak arsip ke direktori kosong. Dari dalam folder hasil ekstraksi, jalankan `./bin/mahistudio` untuk membuka aplikasi desktop. Gunakan `./bin/mstudio --help` untuk CLI dan `./bin/mahistudiod --help` untuk pekerja antrean lokal.

Pertahankan tautan `bin` ke `versions/<versi>` serta struktur folder hasil ekstraksi. Untuk pembaruan dari aplikasi, gunakan folder yang bisa ditulis dengan dukungan tautan simbolis. Di **Setelan → Pembaruan**, masukkan alamat rilis resmi, lalu pilih pemeriksaan manual atau aktifkan pembaruan otomatis saat mulai. Jika belum ada URL yang dikonfigurasi, aplikasi tidak memeriksa rilis. Setelah verifikasi dan pembukaan berhasil, versi sebelumnya tetap tersedia dalam folder versions.

Buka `share/mahistudio/README.md` untuk panduan Chat, langganan MahiRouter, riwayat terenkripsi, reviewer paralel, dan antrean. Simpan ketiga biner dalam direktori yang sama agar **Proses satu** bisa menjalankan daemon.

Contoh tim ada di `share/mahistudio/crew.toml`. Sesuaikan nama model dan endpoint dengan server lokal yang tersedia. Paket ini tidak menyertakan model AI, pustaka sistem, atau layanan latar yang aktif otomatis.

Entri menu `share/applications/mahistudio.desktop` menggunakan `Exec=mahistudio` dan `Icon=mahistudio`. Untuk integrasi menu, direktori `bin` harus ada di `PATH` sesi desktop dan isi `share` harus tersedia di direktori data XDG. Ikon berwarna disusun berdasarkan ukuran di `share/icons/hicolor`. Menjalankan aplikasi langsung dari folder tidak memerlukan pemasangan entri menu.

## Kebutuhan saat berjalan

- Gunakan Linux dengan arsitektur dan pustaka yang cocok dengan mesin pembuat. `NEEDED.txt` memuat nama dependensi ELF langsung setiap biner, termasuk versi ABI libgit2, libcrypto, dan libdbus bila ditautkan dinamis.
- Desktop memerlukan sesi Wayland atau X11. Vault memerlukan D-Bus sesi dan layanan Secret Service yang terbuka, misalnya GNOME Keyring.
- Video latar bersifat opsional dan memakai `/usr/bin/ffmpeg`.
- Verifikasi Rust memerlukan toolchain stabil, Clippy, dependensi proyek yang tersedia lokal, serta `bwrap` dengan dukungan user namespace dan `--tmp-overlay`. Sandbox juga memakai `prlimit` dan `timeout` di `/usr/bin`.

## Membuat arsip dari kode sumber

Jalankan dari akar workspace di Linux. Skrip pengemasan memakai Bash, GNU coreutils, findutils, GNU tar, gzip, sed, dan readelf dari binutils. Bila tersedia, `desktop-file-validate` memeriksa entri menu.

```sh
cargo build --locked --workspace --bins
./packaging/linux/package.sh --profile dev
```

Untuk rilis teroptimasi, gunakan profil yang sama saat kompilasi dan pengemasan.

```sh
cargo build --locked --workspace --bins --release
./packaging/linux/package.sh release
```

Profil `dev` dan `debug` mengambil biner dari `target/debug`. Profil `release` memakai `target/release`. Skrip membaca `CARGO_TARGET_DIR` bila disetel. Gunakan hasil kompilasi native karena label arsitektur mengikuti `uname -m` mesin pengemas.

Skrip hanya mengemas biner yang sudah ada. Ia mencetak jalur arsip `dist/MahiStudio-<versi>-linux-<arsitektur>-<profil>.tar.gz` dan menambahkan nomor bila nama itu sudah terpakai. Berkas lama tetap utuh.
