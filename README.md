# MahiStudio

MahiStudio 0.1.5 adalah pratinjau desktop Rust dan Iced untuk Windows, macOS, dan Linux dalam arsitektur x86-64 dan ARM64. Buka aplikasi untuk mulai chat tanpa folder. Untuk pekerjaan kode, pilih repositori Git dan tinjau perubahan di War Room sebelum menyetujui commit di branch agen.

![Chat umum dan riwayat lokal setelah aplikasi dibuka kembali](docs/desktop.png)

## Instalasi dan bahasa

Pilih paket di [situs resmi](https://studio.mahicenter.cloud/#download) atau [GitHub Releases](https://github.com/Alstore01/MahiStudio/releases). Cocokkan SHA-256 dengan [daftar checksum 0.1.5](releases/0.1.5/SHA256SUMS-0.1.5.txt). Untuk Windows gunakan Setup.exe, untuk Mac gunakan DMG, dan untuk Linux gunakan AppImage, .deb atau paket Arch .pkg.tar.zst. Jika memilih ZIP atau tar.gz, ekstrak seluruh arsipnya. Di Windows jalankan `MahiStudio.exe`, di Linux jalankan `./MahiStudio`, dan di Mac buka `MahiStudio.app`. Paket Universal untuk Mac memuat executable untuk Intel dan Apple Silicon. Rincian format, persyaratan dan cara memeriksa berkas tersedia di [panduan paket](packaging/README.md).

Ganti bahasa menggunakan menu di bilah atas chat, halaman pemilihan ruang, atau **Setelan → Tampilan → Bahasa**. Pilih dari daftar atau ketik kode bahasa dan tekan Enter. Bahasa awal adalah Indonesia. Pilihan tersimpan di direktori konfigurasi sistem dalam berkas `mahistudio/language` dan berlaku untuk seluruh ruang pada profil tersebut.

Tersedia bahasa Indonesia, Inggris, Melayu, Spanyol, Portugis Brasil, Prancis, Jerman, Rusia, Turki, Mandarin sederhana, Jepang dan Korea. Beberapa penjelasan teknis memakai bahasa Inggris. Sebagian notifikasi, pesan sistem dan dialog masih dalam bahasa Indonesia. Terjemahan tersedia secara luring. Bahasa aplikasi tidak mengubah isi chat, kode atau jawaban model.

![Pemilihan bahasa di Setelan](docs/bahasa.png)

## Tampilan dan pembaruan

Aplikasi memakai 97 ikon SVG kustom. Lihat [galeri ikon](assets/icons/index.html). Program Rust menyematkan berkas SVG, merendernya dengan resvg dan menyimpan hasilnya di memori sesuai palet. Enam belas skill memiliki ikon yang berbeda. Penyedia yang dikenali memakai [logo layanan](assets/icons/providers/README.md) dengan warna tersendiri. Model lain mendapat salah satu dari 12 motif lokal. Pemilih berkas mendukung alamat folder, pencarian, dan tampilan berkas tersembunyi. Menu model, skill, provider, serta tool MCP bisa dicari dengan mengetik. Gunakan panah atas dan bawah untuk memilih, Enter untuk konfirmasi, dan Esc untuk menutup. Klik nama ruang di kiri untuk berganti folder. Ctrl+N membuat chat, Ctrl+K mencari percakapan, Ctrl+B menampilkan atau menyembunyikan panel kiri, dan Ctrl+, membuka Setelan.

![Menu model](docs/model.png)

Alamat bawaan pembaruan adalah `https://studio.mahicenter.cloud/updates/`. **Setelan → Pembaruan → Perbarui otomatis saat aplikasi dibuka** aktif untuk pemasangan baru. Pilihan nonaktif dan alamat khusus tetap disimpan. Kosongkan alamat dan tekan Simpan untuk kembali ke alamat resmi. Pemeriksaan saat membuka aplikasi hanya memasang rilis bila kamu belum mulai bekerja. Jika sudah, simpan draf lalu pilih pemasangan manual atau buka lagi nanti.

![Pengaturan pembaruan](docs/pembaruan.png)

Pembaruan memerlukan koneksi terpisah dari API chat dan folder aplikasi yang bisa ditulis. Aplikasi memeriksa tanda tangan Ed25519, platform, versi, ukuran dan SHA-256. Versi baru harus berhasil membuka jendela. Untuk Windows, gunakan Setup atau ekstrak ZIP lengkap. Untuk macOS, pindahkan MahiStudio.app dari DMG atau ZIP ke folder aplikasi dan pertahankan namanya. Untuk Linux gunakan TAR.GZ dan jalankan `bin/mahistudio`. DEB dan Arch mengikuti pengelola paket, AppImage diganti manual.

Untuk beralih dari Windows atau macOS lama, pasang 0.1.5 sekali dari situs resmi. Pengguna Linux TAR.GZ lama yang belum mengatur kanal dapat memakai alamat di atas untuk memeriksa pembaruan.

[Situs MahiStudio](https://studio.mahicenter.cloud/) mengikuti bahasa browser. Pilih bahasa di kanan atas atau kembali ke mode otomatis. Di [halaman unduhan](https://studio.mahicenter.cloud/#instalasi), tombol utama mengikuti sistem operasi dan arsitektur yang dikenali browser. Pilih **Pilihan OS lain** untuk mengambil paket komputer lain. Lihat [panduan web](website/README.md) untuk membangun situs dan kanal pembaruan.

## API Key

Pilih **API Key** di sidebar. Cari layanan seperti DeepSeek, OpenAI atau Gemini, pilih salah satu dari [60 preset](docs/providers.md), periksa Base URL dan masukkan kunci. Beberapa penyedia mempunyai preset terpisah untuk wilayah dan paket berbeda. Klik **Izinkan & impor model** untuk memberi izin koneksi eksternal di ruang ini hingga keluar atau berganti ruang. Pilih model lewat menu chat. Penggunaan berbayar mengikuti syarat penyedia.

![Pencarian, filter tersimpan dan tiga halaman preset API](docs/api-keys.png)

- **Sematkan** menempatkan preset di awal daftar. **Tersimpan** memfilter koneksi dengan kunci tersimpan. **Sinkronkan model** memperbarui daftar. Untuk mengganti kunci, masukkan yang baru sebelum sinkronisasi. **Lupakan koneksi** menghapus kunci dan model di ruang tersebut.
- **Gunakan daftar bawaan** tersedia pada koneksi baru selain MahiRouter. Aktifkan bila penyedia tidak menawarkan katalog. Tinjau ID yang muncul sebelum menyimpan tanpa verifikasi. Sebagian katalog publik juga bisa dibaca tanpa kunci. Hak akses tiap model baru teruji saat chat berhasil.
- Setiap ruang mempunyai satu kunci OS per endpoint. Login akun dan API key tetap terpisah, termasuk di OpenRouter. Saat berganti preset, kolom kunci dikosongkan. **URL kustom** membuka formulir model lokal atau layanan Chat Completions lainnya.

## Login akun dan pemakaian

Buka **Akun AI**. Pilih penyedia, baca peringatannya dan lanjutkan di browser. Setiap penyedia mempunyai koneksi sendiri. Login yang berhasil mengizinkan koneksi eksternal hingga keluar atau berganti ruang. Periksa model dan penerima saat mengirim pesan.

![Sepuluh jalur login termasuk dua pilihan CodeBuddy](docs/accounts.png)

- **Antigravity**, **CodeBuddy**, **CodeBuddy CN**, **GitHub Copilot**, **Cursor**, **Gemini**, **Qoder**, dan **Augment** memakai agen melalui ACP. CodeBuddy menyediakan jalur internasional dan WeChat. Sesi dan metode autentikasi yang tersedia mengikuti penyedia. Komponen dipilih sesuai OS dan arsitektur, diunduh setelah persetujuan dan diperiksa dengan SHA-256 atau SHA-512. Dukungan aktual tiap agen mengikuti penyedia. Ukuran unduhan awal ditampilkan sebelum login. Beberapa komponen menggunakan Node portabel. Kamu tidak harus memasang CLI atau Node secara global.
- Agen eksternal bekerja sendiri. Setelah terhubung, pilih **Pakai** dan model di menu chat. Agen menerima pesan serta lampiran yang dikirim dan dapat mengelola sesi, alat dan riwayat sendiri. MahiStudio menolak permintaan izin alat melalui ACP. **Lepas** menghentikan koneksi dari ruang ini. Kelola sesi perangkat melalui penyedia.
- **Login Codex** dilanjutkan dengan **Continue with ChatGPT**. [OpenAI menentukan model dalam katalog akun](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference). Pilih model Codex bila tersedia. Koneksi ini menggunakan Responses API dan tidak memerlukan Codex CLI. Ketersediaan bergantung pada paket dan izin dari OpenAI. Alur ini ditujukan untuk penggunaan lokal pribadi atau klien sumber terbuka yang memenuhi syarat. Tinjau persyaratan distribusi OpenAI sebelum menerbitkan aplikasi.
- **Login OpenRouter** membuka [persetujuan dan pembuatan kunci khusus aplikasi](https://openrouter.ai/docs/guides/overview/auth/oauth). Tentukan batas kredit di browser. Cabut kunci melalui situs OpenRouter jika sudah selesai.
- ChatGPT dan OpenRouter menggunakan keyring OS. **Sinkronkan** memperbarui katalog. **Pakai solo** mengaktifkan satu model. Keduanya juga bisa dipilih di tim chat dengan ID model yang berbeda. War Room memerlukan konfigurasi penyedia tersendiri.

### Kuota dan batas

**Kuota & pemakaian** menampilkan panggilan dan token yang dilaporkan untuk hari ini, 7 hari atau 30 hari di ruang aktif. Cari penyedia atau pilih **Menipis** untuk melihat batas dengan sisa paling banyak 20%. **Kelola** membuka rincian per model, batas harian dan catatan sisa kuota per kelompok. Waktu reset yang sudah lewat ditandai agar kamu bisa memeriksa ulang.

![Contoh data uji dari server lokal dan catatan manual Antigravity](docs/quota.png)

- **Sinkronkan** membaca status langganan MahiRouter, [batas kredit kunci OpenRouter](https://openrouter.ai/docs/api_reference/limits) dan [saldo DeepSeek](https://api-docs.deepseek.com/api/get-user-balance/) bila terhubung dan izin aktif. Sinkronisasi otomatis opsional berjalan setiap 5 menit selama panel terbuka. Batas permintaan dan token dari header respons API ditampilkan terpisah bila tersedia.
- [CodeBuddy](https://www.codebuddy.ai/docs/cli/release-notes/v2.99.0) dapat mengirim kredit terpakai per giliran. [GitHub Copilot](https://docs.github.com/en/copilot/reference/copilot-cli-reference/acp-server) dapat mengirim ringkasan sesi lewat perintah `/usage`. Saldo yang tidak tersedia dapat dicatat manual dari portal penyedia. Angka lokal dapat berbeda dari tagihan.
- Batas harian per ruang dan per koneksi mengikuti tengah malam perangkat. Angka 0 menonaktifkan batas lokal. Percobaan gagal tetap dihitung. Satu pesan ke agen eksternal dihitung sekali walaupun agen menjalankan beberapa panggilan internal. Compact lokal tidak mengubah riwayat penyedia.

### Memori

Agen yang mendukung kelanjutan sesi atau belum menerima pesan ditidurkan setelah 5 menit tidak aktif. Pengaturan berada di bagian bawah **Akun AI**. Agen aktif kembali saat digunakan dan dapat membutuhkan waktu untuk memuat sesi. Percakapan yang tidak dapat dilanjutkan dibiarkan aktif. **Setelan → Tampilan → Hemat RAM** memilih renderer CPU saat aplikasi Linux dibuka kembali. Biarkan mati agar akselerasi GPU digunakan bila tersedia. Mode ini tidak mengubah mesin inferensi model.

## Chat dan model

1. Buka **Setelan → Model**. Pilih **Lokal / kustom** untuk server yang mendukung Chat Completions. Contoh alamat Ollama adalah `http://127.0.0.1:11434/v1`. Masukkan API key bila perlu. Untuk layanan eksternal, izinkan HTTPS di ruang ini. Izin tersebut berakhir saat keluar atau mengganti ruang.
2. Pilih **Hubungkan & impor model**. Aplikasi membaca katalog model dari Base URL pilihanmu. Bila penyedia tidak menawarkan katalog, isi ID secara manual. Mode manual menyimpan konfigurasi dan baru menguji chat ketika pesan dikirim. Kunci tersimpan melalui keyring OS dan terikat pada URL serta ruang yang dipilih.
3. Di Chat, pilih model utama lalu klik **Tambah anggota**. Centang tiap peninjau dan klik **Selesai**. **Hanya model utama** melepas semua peninjau. Mengangkat seorang anggota menjadi model utama menukar perannya dengan pemimpin sebelumnya. Aplikasi membandingkan ID tanpa membedakan kapital dan mengabaikan akhiran `:latest`. Dua alias berbeda untuk model yang sama di sisi server tidak bisa dideteksi.
4. Di **Setelan → Agen**, atur mode kerja dan izin secara terpisah. Pilihan yang sama tersedia di chat dan War Room. Perubahan tersimpan di ruang yang aktif. Untuk membawa tim chat ke proyek Git, pilih **Buat draf tim War Room**, periksa peran, lalu simpan. Tim aktif tetap dipakai sampai draf baru disimpan.
5. Gunakan Enter untuk mengirim dan Shift+Enter untuk baris baru. Pertanyaan singkat seperti “Kamu siapa?” bisa dijawab langsung oleh aplikasi sebagai MahiStudio Agent. Pesan lain memerlukan server model aktif.

![Pengaturan agen dan anggota tim](docs/agen.png)

### Mode kerja dan izin

| Pilihan | Perilaku |
| --- | --- |
| Plan | Model menyusun rencana, meminta klarifikasi seperlunya dan menunggu. **Lanjut ke Edit** meminta implementasi untuk satu giliran. Tugas Git baru tidak dijalankan selama Plan aktif. |
| Edit | Model langsung mengusulkan perubahan konkret. Chat hanya memberi usulan. Gunakan **War Room** di proyek Git untuk menyiapkan perubahan di worktree. |
| Otomatis | Pilihan awal. Model diminta menentukan apakah tugas butuh rencana atau jawaban langsung. Jika model mengabaikan penanda, jawabannya tampil sebagai jawaban biasa. |
| Request Review | Pilihan awal. Tinjau penerima dan jumlah panggilan sebelum mengirim chat ke tim atau API eksternal. Tugas Git meminta konfirmasi awal. |
| Auto | Chat berjalan bergiliran tanpa konfirmasi awal. War Room memakai pengaturan paralel tim. |
| Turbo | Peninjau bekerja paralel sesuai batas 1–4, awalnya 2. Commit dan pemulihan checkpoint tetap perlu konfirmasi di semua mode. |

Jumlah anggota chat tidak dipatok. Setiap peninjau menerima konteks dan draf. Model utama menggabungkan masukan setiap delapan tinjauan atau di akhir kelompok terakhir. Contohnya, satu pemimpin dan empat peninjau membutuhkan hingga enam panggilan. Katalog, RAM, anggaran token, ukuran konfigurasi Git dan kuota provider tetap membatasi pekerjaan nyata.

**Hentikan** membatalkan sisa antrean chat setelah panggilan aktif selesai. Opsi **Lanjutkan chat jika ada peninjau gagal** menyimpan keterangan kegagalan dan meneruskan peninjauan. Tanpa opsi ini, kesalahan menghentikan giliran. Riwayat dan masukan yang sudah dicatat tetap tersedia.

**Hemat token chat** membatasi riwayat yang disertakan hingga 8 KiB dan keluaran utama hingga 768 token per panggilan. Jika dimatikan, batasnya 64 KiB dan 2.048 token. Setiap tinjauan dibatasi 384 token. Instruksi dan diskusi dalam giliran aktif menambah pemakaian. Di luar ringkasan Compact, jendela konteks mengambil hingga 128 pesan pengguna, rencana dan jawaban terbaru. Draf dan tinjauan lama tetap bisa dibaca di arsip lokal. War Room mempunyai anggaran terpisah di **Tim & model**.

## Langganan MahiRouter

![Pengaturan MahiRouter](docs/langganan.png)

Pilih **Setelan → Model → Langganan MahiRouter**. Aktifkan HTTPS, masukkan kunci MahiRouter milikmu di kolom tersembunyi, lalu pilih **Cek paket & impor model**. Alamat layanan adalah `https://mahirouter.cv/v1` sesuai [dokumentasi MahiRouter](https://mahirouter.cv/docs.html). Opsi **MahiRouter lokal** menggunakan `http://127.0.0.1:20800/v1`. Pembelian dan perpanjangan dilakukan melalui [bot resmi di Telegram](https://t.me/mahicenterrouterbot?start=buy). Tombol di aplikasi membuka tautan tersebut tanpa mengirim kunci.

- **Cek paket saja** mengambil status tanpa mengubah katalog atau menyimpan kunci baru. Jika sudah pernah mengimpor, kosongkan kolom kunci agar aplikasi memakai kunci tersimpan. Status merupakan hasil pengecekan terakhir. Tekan lagi untuk memperbaruinya.
- MahiStudio mengikuti [halaman pemeriksaan paket](https://mahirouter.cv/check.html) dengan `POST /api/client/status` dan `GET /v1/limits` jika tersedia. Informasi mencakup paket, masa aktif, pemakaian, kuota yang dilaporkan, sesi dan perangkat. Daftar model diambil dari `GET /v1/models` dan dibatasi sesuai izin yang dikembalikan. Server tetap menentukan akses saat mengirim chat.
- **Lupakan koneksi** menghapus referensi model dan kunci tersimpan untuk koneksi di ruang ini. Riwayat chat tetap ada. Periksa kembali konfigurasi tim sebelum menjalankan tugas.

## Catatan, MCP dan skill

![Ikon untuk 16 skill bawaan](docs/skill-list.png)

- **Catatan** menghubungkan folder vault Obsidian atau folder `pages` Logseq. Baca catatan Markdown atau teks hingga 64 KiB, tinjau, lalu lampirkan ke chat. Ekspor meminta konfirmasi lalu menulis percakapan lengkap bertahap ke berkas Markdown baru tanpa enkripsi. Draf yang belum dikirim dan ringkasan Compact tidak masuk ekspor. Folder itu bisa disinkronkan oleh aplikasi lain.
- **MCP** mendukung Streamable HTTP di IP loopback untuk versi 2025-03-26 dan 2025-06-18. Masukkan misalnya `http://127.0.0.1:8000/mcp`. Baca resource teks atau pilih tool, tinjau objek argumen JSON dan konfirmasi pemanggilan. Tool bisa mengubah data sesuai izin server. Hasil bisa dilampirkan setelah ditinjau. Dukungan saat ini mencakup JSON, respons SSE sederhana, dan halaman katalog pertama.
- **Skill** menyediakan 16 pilihan termasuk Otomatis, Review kode, Diagnosis bug, Privasi & keamanan dan Bersihkan AI slop. Untuk GitHub publik, masukkan URL akar repo dan pilih pemindaian. Aplikasi menghubungi GitHub untuk membaca daftar berkas dan mengambil teks `SKILL.md` terpilih hingga 16 KiB. Tinjau tanda berkas tersembunyi, skrip dan teks mencurigakan. Pemeriksaan berbasis pola bisa melewatkan konten berbahaya. Impor hanya menyimpan teks sebagai referensi, tanpa menjalankan kode repositori.
- **Tampilan** mengubah warna aksen dan maskot dalam aplikasi. Pilih PNG, JPEG, WebP atau video MP4, MOV, WebM, MKV. Video memerlukan `/usr/bin/ffmpeg` dan berjalan tanpa suara hingga 12 fps saat jendela aktif. Hemat baterai menggunakan satu bingkai.

![Palet Giok pada maskot](docs/warna.png)

## Riwayat lokal

**Riwayat chat** ada di panel kiri. Ctrl+K mencari percakapan langsung saat mengetik. Ctrl+F mencari pesan dalam seluruh chat aktif, termasuk pesan lama yang belum dimuat. Esc kembali ke percakapan. Gunakan **Lebih lama** setelah 30 chat dan **Muat pesan sebelumnya** setelah 40 pesan. Tombol **Hasil saja** menyembunyikan draf dan tinjauan model dari tampilan. Pilih **Cabang** di samping pesan untuk membuat percakapan baru sampai pesan itu saja. Gunakan **Arsipkan** untuk memindahkan percakapan ke daftar **Arsip**. Pilih **Pulihkan** atau kirim pesan baru untuk mengaktifkannya lagi.

**Draf lokal** menyimpan teks yang belum dikirim per chat di vault ruang aktif. Chat baru memiliki satu draf tersendiri per ruang. Teks ditapis sebelum disimpan dan disinkronkan saat mengetik, berpindah, atau menutup aplikasi. Batas draf 256 KiB. Lampiran belum dikirim perlu dipilih ulang. Lampiran yang dikirim masuk ke riwayat pesan dan dapat menjadi bagian konteks selanjutnya. Pengiriman lampiran ke model memerlukan konfirmasi.

**Hanya pesan ini** di atas kolom pesan mengecualikan percakapan lama dan ringkasan dari permintaan model. Instruksi agen dan skill, lampiran terpilih, serta diskusi pada giliran ini tetap disertakan. Setelan berlaku pada ruang aktif sampai diubah lagi. Gunakan **Dengan riwayat** untuk melanjutkan rencana.

### Compact otomatis dan manual

![Panel Compact dengan ringkasan lokal](docs/compact.png)

Klik **Compact** di kolom pesan untuk memeriksa anggaran konteks dan kutipan tersimpan. Pilih **Compact sekarang** atau kirim perintah `/compact` tanpa lampiran. Proses ini mengambil kutipan dari pesan lama secara lokal dan menyimpan ringkasan di vault. Pengetikan perintah tidak memanggil model. **Reset** membuang ringkasan, seluruh transkrip asli tetap tersedia untuk pencarian dan ekspor. Ringkasan bisa melewatkan detail, jadi sebutkan ulang batasan penting jika perlu.

**Setelan → Agen → Compact otomatis** aktif secara bawaan. Sebelum mengirim dengan riwayat, aplikasi memadatkan konteks saat mencapai 80% anggaran atau 96 pesan yang belum diringkas. Anggaran dihitung berdasarkan ukuran teks UTF-8, 8 KiB saat hemat token dan 64 KiB jika dimatikan. Persentase ini berbeda dari hitungan token penyedia. Model utama menerima ringkasan, konteks terbaru yang muat dan permintaan saat ini. Jika panggilan pertama secara eksplisit ditolak karena konteks penuh, MahiStudio mencoba sekali lagi bila konteks dapat diperkecil. Pesan tunggal yang terlalu besar harus dipendekkan. Percobaan ulang berlaku sebelum peninjauan tim, tidak untuk kegagalan peninjau atau revisi akhir.

**Nama ruang** membuka ruang lain. **Chat umum** memakai vault `general` tanpa folder. Setiap folder punya vault, setelan dan koneksi sendiri, termasuk folder biasa tanpa Git. Riwayat tetap di direktori data aplikasi di luar proyek. Arsip tugas Git lama tersedia terpisah.

![Arsip tugas proyek](docs/arsip.png)

Buka **Arsip tugas → Lihat sesi** untuk melihat arsip baca-saja. Cari nama agen, ID tugas, teks, atau baris kode dan tekan Enter. Filter **Patch**, **Hasil tes**, **Review**, dan **Pesan AI** membantu menelusuri satu sesi. Tekan **Detail** untuk membuka isinya. Halaman berisi 16 entri. Gunakan **Berikutnya** untuk menjangkau catatan lama. Batas 100 entri terbaru di tampilan langsung War Room tidak menghapus arsip.

Setiap proses debat yang dimulai membentuk sesi tersendiri, termasuk percobaan ulang dengan ID sama. **War Room** mengarah ke aktivitas terakhir ID tersebut. **Salin ke tugas baru** mengambil tujuan, berkas, dan nomor baris dari sesi pilihan. Jalankan secara manual dengan tim aktif dan HEAD saat ini. Riwayat lama tidak ikut dikirim ke model.

Arsip mencakup instruksi dan konteks yang dikirim, konten jawaban agen termasuk jawaban yang gagal diurai, perubahan yang diuji, ringkasan pemeriksaan Cargo, kritik, penggunaan token, keputusan, ID checkpoint dan commit. Pesan melalui penyaringan rahasia. Aplikasi tidak merekam tombol yang diketik, draf yang belum dikirim, header autentikasi, atau seluruh keluaran mentah proses. Data yang belum direkam versi terdahulu tidak bisa dipulihkan secara retroaktif. Pemeriksaan manual tanpa vault tetap bisa berjalan tanpa riwayat.

Di Linux, berkas terenkripsi berada di `$XDG_DATA_HOME/mahistudio/vaults/<hash-proyek>/history.sqlite3` dengan lokasi bawaan `~/.local/share/mahistudio/vaults/<hash-proyek>/history.sqlite3`. Kunci berada di keyring OS. Salinan basis data saja tidak cukup untuk pemulihan. Gunakan jalur proyek dan keyring yang sama saat membuka ulang. Tidak ada penghapusan otomatis berdasarkan umur atau jumlah sesi. Pemakaian disk akan tumbuh sesuai volume riwayat.

## Coba tanpa model

Dari akar kode sumber, jalankan perintah berikut dengan Rust stabil, Cargo, kompilator C, pkg-config, OpenSSL, dan pustaka pengembangan D-Bus.

```sh
cargo build --locked --workspace --bins
./target/debug/mahistudio
```

Jika memakai arsip Linux, ekstrak lalu jalankan `./bin/mahistudio`. Pilih **Nama ruang** di panel kiri. Tombol **Buat proyek contoh** membuat folder baru bernama `MahiLab` di dalam folder yang dipilih. Untuk proyek yang sudah ada, pilih akar repositori Git dengan setidaknya satu commit. Agen selalu berangkat dari HEAD. Simpan perubahan yang perlu dilihat agen dalam commit terlebih dahulu.

Tekan **Periksa kode** untuk menjalankan Cargo secara offline di sandbox. Pada tugas baru pemeriksaan memakai folder proyek. Pada tugas yang sudah memiliki worktree pemeriksaan memakai folder agen. Verifikasi membutuhkan proyek Rust, Clippy, dependensi yang sudah tersedia secara lokal, dan Bubblewrap dengan dukungan user namespace serta tmp-overlay. Perubahan dari perintah sandbox dibuang setelah proses keluar.

## Jalankan agen

1. Siapkan server lokal dengan endpoint OpenAI-compatible. Aplikasi tidak memasang atau menjalankan model secara otomatis. Preset menggunakan `127.0.0.1:11434` dan dua model `qwen2.5-coder:3b` serta `llama3.2:3b`. Ganti model sesuai server di **Tim & model** lalu klik **Simpan tim**. Vault memerlukan layanan Secret Service Linux yang terbuka.
2. Isi ID tugas baru, tujuan, berkas relatif, dan nomor baris di **War Room**. Pilih **Jalankan tim**. Agen pembuat menerima cuplikan kode dan menghasilkan unified diff. Agen peninjau baru dipanggil setelah pemeriksaan lokal lulus.
3. Buka **Perubahan** untuk memeriksa perbandingan kode dan bukti reviewer. **Setujui commit di branch agen** mencatat perubahan di `mahistudio/<tugas>/<agen>`. Checkout utama tetap utuh. Penggabungan ke branch utama dilakukan terpisah.
4. Gunakan **Arsip tugas** untuk membuka kembali tugas. **Pulihkan** pada checkpoint menyimpan salinan keadaan agen saat ini sebelum mengembalikan berkas dan staging. Checkpoint hanya berlaku pada HEAD yang sama.

![Perubahan sebelum persetujuan](docs/tinjauan.png)

### Menyusun tim

![Tim contoh dengan empat peninjau berbeda](docs/tim.png)

Pilih model hasil impor untuk setiap agen di **Tim & model**. Pilih **Duo**, **Trio paralel**, atau **Hemat token**. Pilih agen untuk mengubah nama, instruksi, dan provider. **Cari model** meminta daftar model dari server lokal yang kamu isi, misalnya `GET /v1/models` untuk endpoint `/v1/chat/completions`. Bila server tidak menyediakan daftar, ketik ID model sendiri. Mengubah model dan endpoint akan memengaruhi semua agen dengan provider yang sama. Gunakan **+ Provider** untuk memisahkan agen terpilih. Salinan provider tidak membawa referensi kunci. Gunakan **Edit TOML** untuk pengaturan lanjutan atau untuk menghapus provider yang tidak lagi dipakai.

**Simpan tim** mengaktifkan perubahan di proyek ini. Tombol preset mengganti draf dan mempertahankan provider HTTP yang sedang dipilih. **Batalkan edit** mengembalikan tim aktif. Pemeriksaan lokal tetap berjalan sebelum reviewer dipanggil.

Di tabel `[limits]`, `review_workers` mengatur ukuran kelompok reviewer dari 1 hingga 4. Nilai bawaan 1 menjalankan reviewer secara berurutan. Jumlah total reviewer bisa lebih banyak. Sistem memesan anggaran seluruh kelompok sebelum memanggil mereka. Keberatan menghentikan pengiriman ke kelompok berikutnya. Beberapa keberatan diteruskan bersama ke pembuat kode. Satu usulan tandingan diuji terpisah. Arbiter opsional bisa memutuskan pada ronde terakhir. Server lokal dapat memproses permintaan secara berurutan meski aplikasi mengirimnya bersamaan.

### Konfigurasi

- `examples/crew.toml` memuat preset dua agen. Nama provider dan agen bebas. Satu alur debat mempunyai satu implementer, satu atau lebih reviewer, dan arbiter opsional. Setiap agen memerlukan ID model yang berbeda. MahiStudio menyamakan kapitalisasi dan akhiran `:latest`. Untuk CLI, pembandingnya berupa program dan argumen. Nama alias server bisa mengarah ke model dasar yang sama.
- `examples/line-edit.toml` ditujukan untuk perubahan satu baris dengan server yang mendukung JSON Schema. Rust menyusun diff dari baris pilihan dan hasil model. Sesuaikan instruksi pendek contoh aritmetika untuk kebutuhan proyekmu.
- Versi arsip menempatkan contoh TOML di `share/mahistudio/`. CLI membaca konfigurasi eksplisit dari `--config`. Editor desktop menyimpan konfigurasinya di vault proyek.
- Adapter CLI menerima satu objek JSON berisi `system`, `input`, dan `max_tokens` lewat stdin dan mengembalikan objek jawaban JSON melalui stdout. Program harus tersedia di sandbox. Login CLI milik pengguna tidak diteruskan.

### CLI dan daemon

Tambahkan direktori biner ke PATH atau gunakan jalur lengkap. Perintah berikut dijalankan dari akar proyek Rust setelah model lokal tersedia.

```sh
mstudio status
mstudio crew example > ./mahi-crew.toml
mstudio crew validate ./mahi-crew.toml
mstudio run hitung --config ./mahi-crew.toml --file src/lib.rs --line 2 --goal "Hindari overflow pada penjumlahan"
mstudio log hitung
mstudio diff hitung coder
```

Jalankan `mstudio tui hitung` di terminal kedua untuk mengikuti aktivitas. Pilih `mstudio approve hitung` setelah membaca diff. Gunakan `mstudio --help` untuk pencarian, shell PTY sementara, snapshot, dan rollback. CLI restore tidak membuat snapshot pengaman otomatis.

Di desktop, isi ID baru dan pilih **Antrekan**. Konfigurasi tim saat itu tersimpan bersama permintaan. Di **Antrean**, pilih **Proses satu** untuk meluncurkan `mahistudiod --once` dari direktori biner yang sama. Setelah pekerjaan berjalan, jendela dapat ditutup selama mesin dan sesi pengguna tetap aktif. Buka kembali **Antrean → Buka tugas** untuk meninjau hasilnya. Daftar memprioritaskan pekerjaan aktif dan menampilkan hingga 100 pekerjaan. Status selesai berarti pekerja selesai menjalankan debat. Persetujuan tetap terpisah.

Untuk antrean CLI, gunakan ID baru dan tambahkan `--queue` saat menjalankan `mstudio run`. Jalankan `mahistudiod --project .` secara terpisah. Opsi `--once` mengambil paling banyak satu pekerjaan. Gunakan `mstudio jobs` untuk melihat antrean. Pekerjaan yang terputus saat diproses perlu diperiksa manual. Menutup desktop tidak menghentikan daemon terpisah, tetapi tugas langsung dari desktop belum dialihkan ke daemon.

## Arsitektur dan batas privasi

| Crate mahistudio | Tanggung jawab |
| --- | --- |
| protocol | Pesan JSON versi 1, aturan peran, fakta pemeriksaan, reservasi anggaran per panggilan |
| vault | SQLCipher, keyring OS, pencarian FTS5, riwayat dan antrean proyek |
| worktrees | Worktree Git, snapshot, rollback, dan commit dengan pemeriksaan kecocokan patch |
| sandbox, harness | Bubblewrap, PTY, pencarian, cuplikan AST Rust, penyaringan data dan verifikasi |
| adapters, orchestrator | Provider HTTP/CLI, pembagian peran, kritik, counterpatch, persetujuan |
| cli, daemon, desktop | CLI dan Ratatui, pekerja antrean, antarmuka Iced |

Renderer Iced mencoba wgpu lalu tiny-skia saat inisialisasi. Mesin inferensi mengelola sendiri akselerasi model. War Room mengirim tujuan, potongan konteks, diff, fakta dan umpan balik terakhir. Anggaran memakai reservasi konservatif berbasis byte, lalu diperbarui dari penggunaan yang dilaporkan provider bila ada. Ini bukan pengukur token presisi untuk setiap model.

Data vault disimpan di direktori data lokal OS berdasarkan jalur kanonik proyek. Perpindahan folder mengubah identitas vault. Berkas di `.mahistudio/worktrees/` dan objek Git termasuk checkpoint tetap berupa data Git biasa di disk. Hindari menyimpan rahasia dalam repositori. Penyaringan berbasis pola dapat melewatkan rahasia yang tidak dikenali.

Antrean daemon dibatasi ke loopback. Desktop mengizinkan layanan model eksternal melalui HTTPS port 443 setelah izin eksplisit dan konfigurasi koneksi. Pemindaian GitHub atas permintaan pengguna juga mengakses internet. Server lokal bisa meneruskan permintaan keluar, jadi gunakan server yang dipercaya. CLI dapat mengizinkan HTTPS secara eksplisit untuk satu tugas melalui `--allow-host`. Gunakan `mstudio key-set nama` dan `key_ref = "nama"` pada provider tepercaya. Jangan menaruh kunci di TOML. Tidak ada telemetri aplikasi. Kode Rust bergantung pada pustaka native termasuk SQLCipher dan libgit2.

Verifikasi otomatis baru mendukung Cargo pada Linux. Sandbox di OS lain menolak eksekusi. Telegram, WhatsApp, integrasi akun CLI interaktif, MCP stdio dan OAuth, LSP, alur paralel umum, tray dan installer lintas OS masih dalam rencana.

## Uji

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p mahistudio-vault --test secret_service -- --include-ignored
```

Uji video tambahan memerlukan FFmpeg dengan dukungan MPEG-4. Jalankan `cargo test --locked -p mahistudio-desktop video_first_frame_and_loop -- --ignored`. Tes biasa memakai repositori sementara dan server HTTP lokal dengan respons tetap. Tes keyring tambahan membutuhkan dbus-run-session dan gnome-keyring-daemon. Untuk mengulang tes inferensi sungguhan, sesuaikan URL dan model dalam konfigurasi satu baris lalu jalankan perintah berikut. Tes hanya mengirim contoh Rust dari repositori sementara ke model lokal.

```sh
MAHI_TEST_CREW="$PWD/examples/line-edit.toml" cargo test --locked -p mahistudio-orchestrator --test war_room local_model_reviews_its_patch -- --ignored --nocapture
```
