---
screen: order-detail
kind: design
source: S-4
purpose: See an order
requirements: [REQ-ORD-001]
---

## Fields
| Field (as shown) | Meaning | Type | Unit / format | Empty allowed | Source | Requirement |
| --- | --- | --- | --- | --- | --- | --- |
| "Total" | order total | decimal | EUR | no | computed by API | REQ-ORD-001 |

## States
| State | Shown when | Image | Requirement |
| --- | --- | --- | --- |
| empty | no items | order-detail--empty.png | REQ-ORD-001 |
| error | server error | — not drawn — | [NEEDS CLARIFICATION: what is shown?; Q-13] |

## Actions and navigation
| Action | Result | Requirement |
| --- | --- | --- |
| Pay | opens payment | REQ-ORD-001 |

## Text keys
| Key | Text shown | Notes (plural, variables, max length) |
| --- | --- | --- |
| total | Total | none |
