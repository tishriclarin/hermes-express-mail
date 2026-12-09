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

## Public documentation review — 2026-12-09

The [OX 8 mobile administration page](https://documentation.open-xchange.com/8/middleware/administration/mobile_api.html) currently displays a deprecation heading, while [8.55.601 change notes](https://documentation.open-xchange.com/8.55.601/middleware/detailed_software_changes.html) describe the mobile API foundation. Treat lifecycle as unresolved for production: the heading alone does not establish an end-of-support date or which exact deployment versions remain supported. Keep /mobile/v1 disabled in Hermes until vendor support status is confirmed for the selected version. Its documented password-to-PAT mode is excluded by Hermes policy; the IdP mode is only a candidate, not verified interoperability.

The [versioned OX HTTP contract 8.55.499](https://documentation.open-xchange.com/components/middleware/http/8.55.499/index.html) documents authorization-code OAuth for enabled modules and mail read/write scopes. This is a candidate reference, not an approved deployment profile. Verify operation-level OAuth support, actual token audience and scopes, public-client S256 PKCE, provider-enforced MFA, and supported lifecycle on an authorized deployment before implementing production requests. No tenant requests or settings changes were performed in this review. No new provider activated.
