# API

JSON over HTTP under `/api`. If `auth_token` is set (see [Access](configuration.md#access)), every endpoint except `/api/health` requires `Authorization: Bearer <token>` or `?token=<token>`. The query parameter is for image URLs and must be percent-encoded. Errors return `{"error": "<message>"}` with a 4xx/5xx status. The message says what went wrong; file paths and internal addresses are only in the server's log.

`{lib}` is a library id; `{asset}` is an asset id from the asset list.

| Method & path | Body | Returns |
|---|---|---|
| `GET /api/health` | | `{status, version, commit, auth_required}`; `commit` is the Git commit the server was built from, `null` if unknown |
| `GET /api/libraries` | | `[{id, name, kind}]` |
| `GET /api/libraries/{lib}/assets?cursor=&limit=` | | `{assets: [{id, name, date, edited, edit_version}], next_cursor}`. `limit` is 1–500, default 100. |
| `GET …/assets/{asset}/thumbnail` | | the original as JPEG or WebP, cacheable |
| `GET …/assets/{asset}/thumbnail?edit=<edit_version>` | | JPEG with the saved edit applied |
| `GET …/assets/{asset}/edit` | | `{recipe, updated_at, edit_version}`; the last two are `null` if never edited |
| `PUT …/assets/{asset}/edit` | `{recipe, name?}` | the saved `{recipe, updated_at, edit_version}` (sanitized) |
| `DELETE …/assets/{asset}/edit` | | 204, removes the sidecar |
| `POST …/assets/{asset}/preview?max_size=1600` | recipe | JPEG; headers `X-Shady-Width`, `X-Shady-Height`. `max_size` is 64–4096. |
| `POST …/assets/{asset}/export` | `{recipe?, format?, quality?, remove_location?}` | the file, as an attachment |

`recipe` follows [edit-format.md](edit-format.md). Export `format` is `jpeg` (default), `png`, `webp` (lossless) or `tiff`; `quality` (JPEG only) defaults to 92. Without `recipe`, export uses the saved edit. `remove_location` (default `false`) leaves the place where the photo was taken out of the file's [metadata](architecture.md#metadata-in-exports).

`edit_version` is a short text that changes when the saved recipe or the server version changes. In the asset list it is `null` for a photo without an edit, and for one whose edit can't be read (`edited` is still `true` then).

The thumbnail with `?edit=` always shows the edit that is saved now, whatever the value. It is cacheable only when the value is the current `edit_version`; otherwise it is sent with `no-store`. Without a saved edit, it is the original.

Status codes: 400 for an invalid request, and for an edit saved by a newer version of Shady 16, 401 for a missing or wrong token, 403 when a server without a token is addressed by an unknown host name, 404 for an unknown library or asset, 422 for an image that can't be decoded or is larger than `max_megapixels`, 429 with `Retry-After` after [too many wrong tokens](configuration.md#access) from the same address (whatever token is sent, the right one included), 500 when an edit can't be read or written, 502 when a library can't be read (for example Immich is down or rejects the key), 503 with `Retry-After` when too many requests are waiting. Saving an edit for a photo that isn't in the library is a 404.
