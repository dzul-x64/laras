# Inventory preview

Copy `main.laras` to an empty, private directory on Linux x64. The CLI writes a local file named
`stock` and reserves `stock.tmp` during a write. Do not point it at real records.

```sh
laras build main.laras inventory
./inventory init 5 15000
./inventory buy 101 4
./inventory
./inventory json
./inventory csv
```

The first three inventory commands print remaining units, successful purchases
and total revenue in rupiah. The three CSV rows are `5,0,0`, `1,1,60000`
and `1,1,60000`. Arguments are unsigned decimal integers without leading zeroes.
Repeating any journaled key with the same quantity returns current totals
without charging again. A legacy snapshot preserves only its latest key.
Each new sale appends 32 bytes after the 104-byte initial snapshot.

| Exit | Meaning |
|---|---|
| 1 | Invalid quantity or arithmetic overflow |
| 2 | Insufficient stock |
| 4 | Recorded key reused with another quantity |
| 64 | Invalid arguments |
| 65 | Invalid record size, format tag or ledger totals |
| 74 | I/O failure, including initialization over an existing record |
| 75 | A writer owns the staging file or a prior write was interrupted |

Read back state after an I/O error. Publication can succeed before stdout fails.
Writers take an exclusive lock, rename the initial snapshot and append subsequent sales. This
does not guarantee power-loss durability. Preserve both files after a crash.
Replay rejects incomplete records. Checks detect accidental damage only.
Replay takes linear space and time on typical inputs. Use trusted local files.

The installed Linux x64 compiler resolves `business`, `data` `http`, `net`, `collections` and `pace` from
its adjacent `lib` directory. A local module with the same name takes precedence.

The two export commands read a single snapshot without recording a sale.
For the example above, `json` prints the following object.

```json
{"stock":1,"sales":1,"revenue_idr":60000}
```

The `csv` export includes the header and one row.

```csv
stock,sales,revenue_idr
1,1,60000
```

## Local HTTP preview

Start with an initialized private store. Run the listener in that directory
and issue the requests from another terminal. The final argument counts
accepted connections, including invalid requests.

```sh
./inventory serve 8091 2
```

```sh
curl http://127.0.0.1:8091/stock
curl -X POST -H 'X-Laras: 1' http://127.0.0.1:8091/buy/102/1
```

The server serializes requests. Each connection carries one bodyless HTTP/1.1
request with a matching numeric Host and at most 2048 bytes of headers.
Use a unique decimal request key followed by a quantity. A repeated purchase
returns current totals. A conflicting key or insufficient stock returns 409.
The CLI and the listener use the same journal and exclusive writer lock.

This is a trusted local demo. The extra header prevents accidental writes
from ordinary forms. It provides no authentication. There is no TLS.
A stalled transfer times out after two seconds. Accept waits for a client.
After a disconnect, retry the same key to resolve an uncertain sale.
