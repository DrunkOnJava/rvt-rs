### Verdict

- No base side: nothing to compare.
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 0 of 12 exports; 12 not validated (the families, which are not validated, a run without the `schema` step, or no export): nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-terrain-concrete, nordic-office-terrain-timber, nordic-office-timber-as-built, nordic-office-timber-permit
- Probe: output from 12 models

  The 25 most common of its 3150 distinct lines, with the number of models printing each:

```
   12  exit 0
    4  joined 1732133 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=decoded_saved_graphics why=- loopless=0 empty_trim=0 closed=fine volume=2.069439 z=160.990814,170.603675 hull=-8
    4  joined 1881698 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=13.589084 z=157.578740,160.990814 hull=-
    4  joined 1760489 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=3.655068 z=172.900262,176.673228 hull=32
    4  joined 1760574 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=3.655068 z=172.900262,176.673228 hull=31
    4  joined 1760766 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=3.655068 z=172.900262,176.673228 hull=35
    4  joined 1760767 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=3.655068 z=172.900262,176.673228 hull=35
    4  joined 2447343 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=decoded_saved_graphics why=- loopless=0 empty_trim=0 closed=fine volume=1.032954 z=172.900262,173.392388 hull=32
    4  joined 2447714 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=1 empty_trim=0 closed=fine volume=1.687158 z=175.869423,176.673228 hull=32
    4  joined 2448081 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=decoded_saved_graphics why=- loopless=0 empty_trim=0 closed=fine volume=5.199202 z=173.392388,175.869423 hull=32
    4  joined 2448278 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=decoded_saved_graphics why=- loopless=0 empty_trim=0 closed=fine volume=1.032954 z=172.900262,173.392388 hull=35
    4  joined 2448346 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=1 empty_trim=0 closed=fine volume=1.687158 z=175.869423,176.673228 hull=35
    4  joined 2448405 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=decoded_saved_graphics why=- loopless=0 empty_trim=0 closed=fine volume=5.199202 z=173.392388,175.869423 hull=35
    3  joined_total type=IFCWALL closed=no loopless=yes elements=3
    3  joined 1622305 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=decoded_saved_graphics why=- loopless=0 empty_trim=0 closed=fine volume=38.854962 z=162.631234,167.979003 hull=-
    2  joined 1347017 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=14 empty_trim=2 closed=fine volume=331.934843 z=160.203412,170.603675 hull
    2  joined 1427007 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=6 empty_trim=0 closed=fine volume=38.905462 z=160.990814,170.603675 hull=-
    2  joined 1434585 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=18.575514 z=160.990814,169.619423 hull=-
    2  joined 1435205 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=1 closed=fine volume=25.852808 z=160.990814,169.619423 hull=-
    2  joined 1435207 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=19.504290 z=160.990814,169.619423 hull=-
    2  joined 1436022 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=1 closed=fine volume=28.937074 z=160.990814,169.619423 hull=-
    2  joined 1437586 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=8 empty_trim=4 closed=fine volume=113.675896 z=180.216535,189.009186 hull=
    2  joined 1437601 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=1 empty_trim=0 closed=fine volume=45.541794 z=180.216535,190.387139 hull=-
    2  joined 1445914 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=0 closed=fine volume=32.596015 z=180.216535,189.091207 hull=-
    2  joined 1445915 type=IFCWALL parts=1 source=partition_element_record_join_trimmed status=partial_saved_graphics why=- loopless=2 empty_trim=1 closed=fine volume=11.614994 z=180.216535,189.091207 hull=-
```

