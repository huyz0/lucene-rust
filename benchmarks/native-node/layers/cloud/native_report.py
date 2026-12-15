"""Summarize bounded native probe windows (prefix totals, exclusive only where noted)."""
import csv
import json
import statistics as st
import sys

writer = csv.writer(sys.stdout,lineterminator='\n')
writer.writerow(['variant','windows','header_us','lookups','chunks','decompress_us','units',
                 'decode_inclusive_us','stored_bytes','decoded_bytes','amplification','handle_us',
                 'sink_us','batch_inclusive_us','batches'])
for name in sys.argv[1:]:
    with open(name) as f:
        samples = [json.loads(line[6:]) for line in f if line.startswith('FETCH ')]
    assert all(row[12] == 100000 for row in samples)
    header, lookups, _, chunks, decompress, units, decode, stored, decoded, handle, sink, batch, _, fills = [
        st.median(column)/1000 for column in zip(*samples)]
    writer.writerow([name.split('/')[-1].split('.')[0],len(samples),*(round(v,4) for v in (
        header/1000,lookups,chunks,decompress/1000,units,decode/1000,stored,decoded,decoded/stored,
        handle/1000,sink/1000,batch/1000,fills))])
