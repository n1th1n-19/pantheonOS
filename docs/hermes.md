# Hermes: the API gateway

Hermes puts an OpenAI-style API in front of Athena (`llama-server` in router mode) and adds two
checks:

- Every request needs a token: `Authorization: Bearer TOKEN`. Without one, or with a wrong one, the
  answer is 401 and the request never reaches Athena.
- A request naming a catalog model that is not loaded is checked against free memory first, with
  Mimir's fit check. A model that does not fit gets 503 with the numbers:

```json
{"error":{"code":"insufficient_memory","message":"granite-4.2-3b needs 2643 MiB and only 2319 MiB available; try a smaller model","type":"invalid_request_error"}}
```

Athena keeps one model loaded, so the memory of a model it would unload to make room counts as
free. Models outside the catalog are passed through; Athena decides.

Everything else goes to Athena as it is, streaming included: `/v1/chat/completions`,
`/v1/models`, `/models/unload` and the rest of llama-server's API.

## Tokens

Tokens live in `/etc/pantheon/hermes-tokens`, one per line, readable by root only. systemd hands
the file to Hermes as a credential, so the service itself runs as an unprivileged user.

```sh
hermes new-token | sudo tee -a /etc/pantheon/hermes-tokens
sudo systemctl restart pantheon-hermes
```

## Opening it to the LAN

Hermes listens on `127.0.0.1:8081` until the owner opens it:

```sh
echo LISTEN=0.0.0.0:8081 | sudo tee /etc/pantheon/hermes.conf
sudo systemctl restart pantheon-hermes
```

There is no TLS yet (phase 5, with Anubis and QR pairing), so a token sent over Wi-Fi can be read by
anyone on the same network. Open it only on a network you trust, or reach it over SSH:
`ssh -L 8081:127.0.0.1:8081 pantheon@PHONE`.

## From a PC

```sh
curl -H "Authorization: Bearer $TOKEN" http://PHONE:8081/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"lfm2.5-1.2b","messages":[{"role":"user","content":"Hello"}]}'
```

Any OpenAI client works with base URL `http://PHONE:8081/v1` and the token as the API key. Model
names are Mimir catalog ids (`mimir list`).
