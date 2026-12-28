# chemilva

Offline SDS, GHS, chemical regulation and mixture screening. It checks supplied,
sourced information and does not certify legal compliance.

`default` enables `sds`, which needs `ghs` and `regulatory`. `hs` adds HS code
tables, and `full` enables everything. Mixtures live in `chemilva::regulatory::mixture`. Shared types are in
`chemilva::core`. See [the documentation](https://github.com/kent-tokyo/chemilva/blob/master/docs/chemilva/README.md).
