# Provider verification — 2026-11-29

GoDaddy announced its Email API on 2026-09-29: https://developer.godaddy.com/en/docs/api-users/changelog/email-api-launch

The documented API is for mailbox eligibility, provisioning, listing and lookup. Its PAT scopes are mailbox administration scopes, not message read/send authorization. See https://developer.godaddy.com/en/docs/api-users/email and https://developer.godaddy.com/en/docs/api-users/email/mailboxes/manage-mailboxes .

GoDaddy separately documents administration of Microsoft 365 organizations: https://www.godaddy.com/help/what-is-the-email-office-dashboard-26408 . Actual customer mailbox SKU is not verified. No approved GoDaddy-hosted message API with delegated MFA has been established. Do not request PATs for message access or provision new mailboxes. No Graph substitution, Titan purchase or legacy fallback. No live account accessed.

Release gate: obtain official message-level API documentation, delegated authentication and MFA policy evidence, supported tenant/product confirmation, and an authorized test account. Until then only mock-provider development is enabled.
