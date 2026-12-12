# P1 Docker 初始建立候選

來源基準：`rust_ai_ring@162c11b90ed13b18b4dba78f42a282e1be1266c6` 加本地候選 patch。Docker 只適用 Chat 與 Analytics，與兩案的原生部署並行；部署只到**首次啟動成功**。Pet 僅安裝並啟用 Linux／Windows 原生桌面 GUI。啟動後的業務、重啟讀回、自動更新、停發與恢復另歸各系統項目和 P1.5 Gate。

## Chat 與 Analytics：從空白環境到首次啟動

1. 在隔離 Linux 主機依 [Docker 官方 Ubuntu 安裝說明](https://docs.docker.com/engine/install/ubuntu/) 安裝 Docker Engine 與 Compose plugin。先確認 `docker version`、`docker compose version`，並由具權限的管理者保管 Docker 操作資格。
2. 建立**不納入版控**且只有部署管理者可讀的環境檔。Compose 需要 `CHAT_ADMIN_ORIGIN`、`ANALYTICS_DB_PASSWORD`、`ANALYTICS_DATABASE_URL`、`ANALYTICS_CHAT_TOKEN`、`ANALYTICS_PET_TOKEN`。`ANALYTICS_DATABASE_URL` 指向 Compose 內 `postgres:5432/analytics`，帳號 `analytics`，密碼與 `ANALYTICS_DB_PASSWORD` 一致；URL 中的保留字元必須正確編碼。不可將密碼或 token 放進 Dockerfile、Git、image 或執行紀錄。Chat SQLite 位於獨立 `chat-data` volume，Analytics PostgreSQL 位於 `analytics-pg` volume。
3. 在儲存庫根目錄執行 `docker compose --env-file <受保護環境檔> -f deploy/docker/compose.yaml build`，接著執行 `docker compose --env-file <受保護環境檔> -f deploy/docker/compose.yaml up -d postgres chat analytics`。確認 `docker compose ... ps` 中 PostgreSQL 為 healthy、Chat 與 Analytics 為 running，且在主機執行 `curl --fail http://127.0.0.1:3000/health` 與 `curl --fail http://127.0.0.1:3100/healthz` 可連線；此處只判定首次啟動，不代替業務就緒或 G2。實際 image digest、產品 SHA、設定版本、主機／runtime 及啟動結果須獨立保存。

Compose 將兩個 Web 服務只映射至主機 `127.0.0.1`；正式對外 HTTPS／網域／憑證與隔離試營運授權仍依 OPS 建立。產品程式在原生環境維持原本 loopback 預設；容器內以 `CHAT_BIND_ADDR`、`ANALYTICS_BIND_ADDR` 指定 `0.0.0.0`。Chat 的 Leptos static 與 server 由同一次建置複製，Analytics 的 migration 編進 binary。PostgreSQL 首次建立與程序啟動是部署；首次改密、事件上報、重啟讀回、A→B 更新和恢復另行驗收。

本地環境沒有 Docker Engine／Compose，Chat／Analytics image build、容器啟動及資料隔離目前為 **NOT_RUN**。首次建立程序與線上 GitHub Release／G1–G4 驗收分開判定。