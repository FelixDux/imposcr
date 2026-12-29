# Keep the Rust version in step with imposclib/rust-toolchain.toml
FROM rust:1.85.1-bookworm AS rust

FROM python:3.13-bookworm AS builder
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /usr/local/cargo /usr/local/cargo
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN python -m pip install "maturin>=1.9.4,<2"

WORKDIR /imposclib
COPY ./imposclib .
RUN maturin build --interpreter python3.13 --release --strip --out /wheels

FROM python:3.13-slim-bookworm

WORKDIR /imposc

# Install the requirements first, so that they are cached when only the code changes
COPY ./imposc/requirements*.txt ./
RUN python -m pip install -r requirements.txt

COPY --from=builder /wheels /wheels
RUN python -m pip install /wheels/*.whl

COPY ./imposc .

ENV PYTHONPATH="/imposc"

EXPOSE 8000

CMD [ "uvicorn", "main:app", "--host", "0.0.0.0", "--port", "8000" ]
