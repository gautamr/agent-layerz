# refunds deltas

## ADDED

### REQ-ORD-002 Refund total
When a refund is approved, the system shall refund the order total.

Scenario: Approve a refund
  Given a paid order
  When the refund is approved
  Then the total is refunded
