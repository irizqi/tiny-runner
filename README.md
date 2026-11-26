# tiny-runner

Minimal trusted-network job runner.

Requires:

- Rust
- Git
- SQLite-compatible storage
- Podman

## Menjalankan aplikasi

```sh
mkdir -p data
cp .env.example .env
set -a
. ./.env
set +a
cargo run --release
```

## Menjalankan dengan Docker Compose

```sh
cp .env.example .env
mkdir -p output
docker compose up --build -d
curl http://localhost:3000/health
```

Gunakan target output di bawah `/output`, misalnya `/output/my-app`.
Folder host ditentukan oleh `OUTPUT_DIR` dan default ke `./output`.

Compose menjalankan container dengan `privileged: true` karena Podman berjalan secara nested di dalam container.
Gunakan hanya pada host khusus runner. Untuk isolasi lebih kuat, jalankan binary langsung dengan rootless Podman di host.

```sh
docker compose logs -f runner
docker compose down
```

## Keamanan

Semua job route memerlukan header `X-ApiKey`. Route `/health` tidak memerlukan autentikasi.

`ALLOWED_IPS` bersifat opsional dan menerima daftar exact IP yang dipisahkan koma.
Jalankan service di belakang TLS agar API key dan Git bearer token tidak dikirim sebagai plaintext.
Token diteruskan ke Git melalui process environment, tidak disimpan, dan tidak dimasukkan ke log.

## Membuat job

```sh
curl \
  -H 'X-ApiKey: ...' \
  -H 'Content-Type: application/json' \
  http://localhost:3000/jobs \
  -d '{
    "source": {
      "type": "git",
      "url": "https://github.com/org/repo.git",
      "ref": "main",
      "access_token": "optional"
    },
    "build": {
      "type": "podman",
      "image": "docker.io/library/alpine:latest",
      "run_command": "mkdir -p dist && echo ok > dist/result.txt",
      "env": {"CI": "true"}
    },
    "target": {
      "type": "dir",
      "output": "/srv/tiny-runner-output/example",
      "artifact_paths": ["dist"]
    }
  }'
```

## Endpoint job

- `GET /jobs/{id}` — melihat status job
- `DELETE /jobs/{id}` — membatalkan job
- `GET /jobs/{id}/logs` — mengunduh log
- `GET /jobs/{id}/artifacts` — melihat daftar artefak
- `GET /jobs/{id}/artifacts/{path}` — mengunduh artefak

## Batasan runtime

Target output harus berupa path absolut. Artefak berupa file atau direktori dipublikasikan ke target output dan API artefak; setiap artifact path harus relatif, tanpa `..`. Isi direktori disalin rekursif dengan path direktori terpilih tetap dipertahankan. Symbolic link ditolak dan tidak pernah diikuti.

Nilai artifact path `.` menyalin seluruh isi workspace langsung ke root target output dan root artefak internal, kecuali `.git` yang merupakan metadata sumber dan mungkin sensitif. Gunakan direktori output build khusus (misalnya `dist`) bila memungkinkan untuk menghindari publikasi file workspace yang tidak diperlukan.

Job Podman berjalan tanpa network, capabilities, atau privilege escalation. Batas default:

- CPU: 1
- Memory: 1 GiB
- PID: 256

Pembatalan mengirim `SIGTERM` ke Podman.
Record dan file job selesai dihapus setelah durasi `RETENTION_SECS`.
