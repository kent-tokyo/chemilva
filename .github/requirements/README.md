# Hash-pinned CI Python requirements

Workflows install these with `pip install --require-hashes`. `*.in` lists the
top-level pins and `*.txt` is generated. To change a pin, edit the `.in` file,
run `compile.sh` (needs uv), and commit both files.
