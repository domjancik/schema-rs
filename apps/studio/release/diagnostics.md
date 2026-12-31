# Hosted Stagehand diagnostics

Open /diagnostics.html on the Temple deployment and use the Stagehand administrator code. This code grants access to conversations as well as invite management. Restrict it to trusted operators. A project link or an AI invite grants no diagnostics access.

The page loads 100 turns at a time. Error count, session count and p95 latency describe the loaded rows matching the filters. One browser page session may contain multiple prompts, inspections and repairs. A proposal means the planner returned edits. It does not establish that Studio applied or validated them.

Click a turn to inspect the redacted request, history, replies, proposed actions, provider responses, tokens, timings and planner decisions. Choose Show session for related requests. Lock clears the view. The session locks after 15 minutes.

Download replay to a private directory. From apps/studio run `node release/cloud/replay.cjs path/to/recording.json`. This runs the installed planner using captured responses without a model, project, invite or output device. A match compares planner results after masking. Masking can change identifiers. Transport failures without a response and final editor rendering cannot be reproduced this way. Delete downloaded copies after investigation.

Recording is enabled by the Temple package only. A user can cancel before transmitting. Older clients without the notice receive HTTP 428. Invalid credentials do not create conversation records. Server logs include only failure stage, status and trace ID. A storage failure is logged and does not invalidate a successful draft. Local recipes, unsent text and browser crashes are outside the server capture.

Private records expire from reads after 30 days. Production schedules daily cleanup at 03:13 UTC. Preview environments require the same Blob store or their own cleanup schedule. Monitor /api/expire for errors. The cleanup endpoint can only remove expired, well-formed diagnostic objects. Never use replay files as application assets.
