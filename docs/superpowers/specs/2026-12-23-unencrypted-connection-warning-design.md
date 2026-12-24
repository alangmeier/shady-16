# Warning for an unencrypted connection

Decided on 2026-12-23.

## Intent

Someone about to send their token over plain HTTP to a server on the internet should know that others can read it.

## Approaches

- **Refuse `http://` for public servers**: safe, but it locks out people who know what they are doing. Rejected.
- **A dialog on Connect**: one more thing to dismiss, and too late to be calm about. Rejected.
- **A line on the connect screen** (chosen): visible while typing, before anything is sent.

## Decision

Between the token field and the Connect button, an open padlock (20 px, accent) and small text: "Not encrypted: others can read your token and photos on the way to photos.example.com. Use https:// if your server supports it."

- It shows only when all three are true: the address uses `http://`, the server is public, and a token is entered. It follows every keystroke.
- An address without a scheme already gets `https://` when it is public, so this takes a typed `http://`, or a web app opened over it.
- It looks the same at every width.

## Constraints

- It never blocks connecting.
- `localhost`, the home network and VPNs stay quiet, because plain HTTP is normal there (`isPrivateHost`).
- No new colours. It is not red: that is for errors.
- Screen readers announce it when it appears.
