# Countdown while sign-in is blocked

Decided on 2027-01-02.

## Intent

After too many wrong tokens, the server refuses every token for up to a minute. Someone waiting on the connect screen should see how long is left, and when to try again.

## Approaches

- **Keep the still message**: the number is wrong a second later. Rejected.
- **Count down, and keep Connect active**: pressing it early is refused anyway. Rejected.
- **Count down, and disable Connect** (chosen): it shows that trying earlier is pointless, and when the wait is over.

## Decision

The message stays where errors are shown: "Too many wrong tokens. Try again in 40 seconds." The number goes down every second, and Connect is disabled. After that, the message is "You can try again now." in the normal text colour, and Connect works again.

- The seconds come from the `Retry-After` header. Without it, the server's message is shown as it is.
- Editing the server address ends the countdown, because the wait belongs to the other server.
- It looks the same at every width.

## Constraints

- The layout doesn't move while counting. Digits all have the same width.
- Screen readers announce the start and the end, not every second.
- No new colours or dependencies.
