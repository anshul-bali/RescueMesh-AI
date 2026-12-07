# Oracle Cloud Infrastructure Compute & Database Setup

- Compute containers (`rescuemesh-api`, `rescuemesh-worker`) bind strictly to `127.0.0.1` and mount the Oracle Autonomous AI Database mTLS wallet read-only at `/opt/oracle/wallet`.
- Schema migrations live in `migrations/oracle/`.
- Do not commit `.env` or wallet files into version control.
