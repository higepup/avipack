# Dance clips: sources and terms

The `.avclip` files in this folder are the Bones preview's motion-capture dances (task 120). They are converted
from motion capture data made by others and stay under that data's own terms, **not under the app's MIT license**.

## CMU Graphics Lab Motion Capture Database

The data used in this project was obtained from mocap.cs.cmu.edu.
The database was created with funding from NSF EIA-0196217.

The database may be used freely, for any purpose (mocap.cs.cmu.edu, "Use this data!"). The clips were made from the
"CMU BVH" conversion of the database (the MotionBuilder-friendly BVH release, cgspeed), whose converter adds no
restrictions of its own.

| Clip | File | Source file (CMU trial) | Part used | Seconds | Bytes |
| --- | --- | --- | --- | --- | --- |
| Slow dance 1 | `slow-dance-1.avclip` | `49_09.bvh`: subject 49, dance, arms held high, side arabesque | 2.97-11.00 s | 8.03 | 32 346 |
| Slow dance 2 | `slow-dance-2.avclip` | `49_12.bvh`: subject 49, dance, lean forward, arching arms | 1.30-9.30 s | 8.00 | 32 214 |
| Lambada | `lambada.avclip` | `55_02.bvh`: subject 55, lambada dance | 1.43-12.10 s | 10.67 | 42 774 |
| Salsa | `salsa.avclip` | `60_01.bvh`: subject 60, salsa dance | 2.70-14.50 s | 11.80 | 47 262 |
| Chicken dance | `chicken-dance.avclip` | `18_15.bvh`: subject 18, chicken dance | 0.43-8.90 s | 8.47 | 34 062 |
| Bear dance | `bear-dance.avclip` | `55_12.bvh`: subject 55, dancing bear | 0.83-15.60 s | 14.77 | 59 010 |
| Idle sway | `idle-sway.avclip` | `137_23.bvh`: subject 137, graceful lady wait | 28.27-37.23 s | 8.97 | 36 042 |
| Waiting | `waiting.avclip` | `40_10.bvh`: subject 40, wait for bus | 35.57-45.43 s | 9.87 | 39 606 |

Changes made: the humanoid bones' rotations only (no fingers), resampled to 30 frames a second, the part named
above with its last 0.3 s faded into its start so it loops, turned to face forward, the hips' travel across the floor
taken out. Made with `cargo run -p avipack-core --example dance_clips` (doc/generation.md, dance clips).
