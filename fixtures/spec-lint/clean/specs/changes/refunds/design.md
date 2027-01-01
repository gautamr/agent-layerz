# refunds design

## Options
Refund through the order store, or through a separate ledger. The ledger keeps refunds apart
from orders, which the audit needs.

## Test strategy
The refund total is proved by one test at the service level.
Addresses: REQ-ORD-002

## Architecture ADDED

### ARC-ORD-002 Refund ledger
The ledger records each refund against its order.
Addresses: REQ-ORD-001, REQ-ORD-002
