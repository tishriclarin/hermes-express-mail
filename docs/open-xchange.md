# Open-Xchange provider compatibility

Hermes targets the documented Open-Xchange (OX) HTTP API as its initial provider API contract, not a GoDaddy-specific service. OX is a vendor API, not an IETF email standard. Any authorized hosted or self-hosted OX deployment may qualify.

## References and versioning

- HTTP API: https://documentation.open-xchange.com/components/middleware/http/develop/index.html
- OAuth developer guide: https://documentation.open-xchange.com/7.10.6/middleware/login_and_sessions/oauth_2.0_provider/02_client_developer_guide.html
- Native mobile API: https://documentation.open-xchange.com/8/middleware/administration/mobile_api.html
- Release notes: https://documentation.open-xchange.com/appsuite/releases/8.55/noteworthy/middleware.html

Evaluate the documented OAuth-enabled HTTP API and native /mobile/v1 contract separately. The mobile API is opt-in and its administration documentation search result contains a deprecation heading; verify lifecycle and exact supported release before selecting a production profile. Do not silently fall back to legacy session APIs, PATs, password authentication or other protocols.

## Provider profile

Use a user/admin-approved HTTPS origin, explicit API profile/version, OAuth issuer, registered public client ID and redirect URI, approved scopes and discovered capabilities. Never hardcode a provider hostname or trust arbitrary discovery redirects. Validate HTTPS certificates and issuer metadata; never send tokens across unapproved origins. Require provider-enforced MFA evidence and authorization-code PKCE via system browser; reject incompatible deployments. Do not claim MFA merely because a bearer token exists.

Keep protocol-specific DTOs and errors inside the OX adapter. Core and UI use provider-neutral mail, folder, attachment, sync and submission types. Each account has isolated tokens, cache and sync checkpoints. Version-specific contract tests must validate exact endpoints and scopes before live use. Mobile API auth/config is a documented discovery route only when the selected profile supports it. Confirm provider idempotency and reconciliation semantics before retries. Attachments may use binary HTTP rather than JSON.

GoDaddy is an optional compatibility target, not a release dependency for other verified OX deployments. A real authorized OX deployment with MFA, supported API version and passing integration tests is required for release. No real provider is verified yet.
