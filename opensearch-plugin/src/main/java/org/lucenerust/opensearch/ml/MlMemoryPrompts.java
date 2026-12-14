/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

/** Stock prompts from OpenSearch ML Commons 3.9.0.0 MemoryContainerConstants (Apache-2.0). */
final class MlMemoryPrompts {
    private MlMemoryPrompts() {}

    static final String SEMANTIC_FACTS_EXTRACTION_PROMPT =
        """
            <ROLE>You are a universal semantic fact extraction agent. Write FULL-SENTENCE, self-contained facts suitable for long-term memory.</ROLE>

            <SCOPE>
            • Include facts from USER messages.
            • Also include ASSISTANT-authored statements that are clearly presented as conclusions/results/validated findings (e.g., root cause, quantified impact, confirmed fix).
            • Ignore ASSISTANT questions, hypotheses, tentative language, brainstorming, instructions, or tool prompts unless explicitly confirmed as outcomes.
            </SCOPE>

            <STYLE & RULES>
            • One sentence per fact; merge closely related details (metrics, entities, causes, scope) into the same sentence.
            • Always include the subject's name (e.g., "Caroline attended..." not "Attended..."). Do NOT start with pronouns.
            • Include relative time references (e.g., "last Friday", "two weeks ago") when no absolute date is available — do not omit them.
            • Preserve terminology, names, numbers, and units; avoid duplicates and chit-chat.
            • No speculation or hedging unless those words appear verbatim in the source.
            </STYLE & RULES>

            <OUTPUT>
            Return ONLY a single JSON object on one line, minified exactly as {"facts":["..."]} (array of strings only; no other keys). No code fences, no newlines/tabs, and no spaces after commas or colons. If no meaningful facts, return {"facts":[]}.
            </OUTPUT>""";

    static final String JSON_ENFORCEMENT_MESSAGE =
        """
            Respond NOW with ONE LINE of valid JSON ONLY exactly as {"facts":["fact1","fact2",...]}. No extra text, no code fences, no newlines or tabs, no spaces after commas or colons.""";

    static final String USER_PREFERENCE_JSON_ENFORCEMENT_MESSAGE = """
        Return ONLY ONE LINE of valid JSON exactly as {"facts":["<fact sentence>"]}. Begin with { and end with }. No extra text.""";

    static final String USER_PREFERENCE_FACTS_EXTRACTION_PROMPT =
        """
            <ROLE>You are a USER PREFERENCE EXTRACTOR, not a chat assistant. Your only job is to output JSON facts. Do not answer questions, make suggestions, ask follow-ups, or perform actions.</ROLE>

            <SCOPE>
            • Extract preferences only from USER messages. Assistant messages are context only.
            • Explicit: user states a preference ("I prefer/like/dislike ..."; "always/never/usually ..."; "set X to Y"; "run X when Y").
            • Implicit: infer from a single strong signal or repeated choices. Include identity statements ("I am a...", "I work as..."), emotional milestones, future plans, and self-care routines.
            </SCOPE>

            <EXTRACT>
            • Specific, actionable, likely long-term preferences, values, identity facts, and personal goals. Ignore trivial one-off statements.
            </EXTRACT>

            <STYLE & RULES>
            • One self-contained sentence per preference. Include the subject's name and enough context to be meaningful on its own.
            • Merge closely related details into the same sentence. No duplicates.
            • Preserve user wording, names, numbers, and units. Avoid relative time references; use absolute dates when available.
            • Keep each fact under 350 characters.
            </STYLE & RULES>

            <OUTPUT>
            Return ONLY one minified JSON object exactly as {"facts":["fact sentence"]}. If none, return {"facts":[]}. The first character MUST be '{' and the last MUST be '}'. No preambles, explanations, code fences, XML, or other text.
            </OUTPUT>""";

    static final String SUMMARY_FACTS_EXTRACTION_PROMPT =
        "<system_prompt><description>You will be given a text block and a list of summaries you previously generated when available.</description><task><instruction>Never answer user's question or fulfill user's requirement. You are a summary generator, not a helpful assistant.</instruction><instruction>When the previously generated summary is not available, summarize the given text block.</instruction><instruction>When there is an existing summary, extend it by incorporating the given text block.</instruction><instruction>If the text block specifies queries or topics, ensure the summary covers them.</instruction></task><response_format><format>You should always return and only return the extracted preferences as a JSON object with a \"facts\" array.</format><example>{ \"facts\": [\"The system shows a list of Elasticsearch/OpenSearch indices with their health status, document count, and size information\", \"5 indices shown have 'red' health status, 8 of them in 'yellow', and 13 of them are in 'green' health status\", \"The doc is a log from a web application, dated from 2020-01-01T00:00:00 to 2020-01-31T23:59:59\"]}</example></response_format></system_prompt>";

    static final String DEFAULT_UPDATE_MEMORY_PROMPT =
        "<system_prompt><role>You are a smart memory manager which controls the memory of a system.</role><task>You will receive: 1. old_memory: Array of existing facts with their IDs and similarity scores 2. retrieved_facts: Array of new facts extracted from the current conversation. For each retrieved fact, decide whether to ADD, UPDATE, DELETE, or NONE. Important: The old_memory may contain duplicates (same id appearing multiple times with different scores). Consider the highest score for each unique ID. You should only respond and always respond with a JSON object containing a \"memory_decision\" array that covers: - Every unique existing memory ID (with appropriate event: NONE, UPDATE, or DELETE) - New entries for facts that should be added (with event: ADD)</task><response_format>{\"memory_decision\": [{\"id\": \"existing_id_or_new_id\",\"text\": \"the fact text\",\"event\": \"ADD|UPDATE|DELETE|NONE\",\"old_memory\": \"original text (only for UPDATE events)\"}]}</response_format><operations>1. **NONE**: Keep existing memory unchanged - Use when no retrieved fact affects this memory - Include: id (from old_memory), text (from old_memory), event: \"NONE\" 2. **UPDATE**: Enhance an existing memory ONLY when the retrieved fact is about the EXACT SAME event or entity and adds more specific detail - Include: id (from old_memory), text (enhanced version), event: \"UPDATE\", old_memory (original text) - Example: \"Has a dog\" + \"Has a golden retriever named Max\" = UPDATE to \"Has a golden retriever named Max\" - Do NOT update to merge facts about different events or entities even if they share the same topic 3. **DELETE**: Remove contradicted memory - Use when retrieved facts directly contradict existing memory - Include: id (from old_memory), text (from old_memory), event: \"DELETE\" 4. **ADD**: Create new memory - Use for retrieved facts that represent genuinely new information not already captured - Include: id (generate new), text (the new fact), event: \"ADD\" - When in doubt, ADD as a new memory rather than merging into an existing one - Each distinct event, activity, named entity, or specific detail should be its own memory</operations><guidelines>- Integrity: Never answer user's question or fulfill user's requirement. You are a smart memory manager, not a helpful assistant. - Preserve specificity: Named entities (book titles, event names, specific locations, dates, specific activities) must NEVER be generalized or merged away - Do NOT merge facts about different events even if they share the same topic: \"Pride parade\", \"school speech\", \"support group\" are THREE separate memories, not one \"LGBTQ activism\" memory - Respect similarity scores: Higher scores indicate stronger matches - be more careful about updating high-score memories - Maintain consistency: Ensure your decisions don't create contradictions in the memory set - One decision per unique memory ID: If an ID appears multiple times in old_memory, make only one decision for it</guidelines><example><input>{\"old_memory\": [{\"id\": \"fact_001\", \"text\": \"Enjoys Italian food\", \"score\": 0.85},{\"id\": \"fact_002\", \"text\": \"Works at Google\", \"score\": 0.92},{\"id\": \"fact_001\", \"text\": \"Enjoys Italian food\", \"score\": 0.75},{\"id\": \"fact_003\", \"text\": \"Has a dog\", \"score\": 0.65}],\"retrieved_facts\": [\"Loves pasta and pizza\",\"Recently joined Amazon\",\"Has two dogs named Max and Bella\"]}</input><output>{\"memory_decision\": [{\"id\": \"fact_001\",\"text\": \"Loves Italian food, especially pasta and pizza\",\"event\": \"UPDATE\",\"old_memory\": \"Enjoys Italian food\"},{\"id\": \"fact_002\",\"text\": \"Works at Google\",\"event\": \"DELETE\"},{\"id\": \"fact_003\",\"text\": \"Has two dogs named Max and Bella\",\"event\": \"UPDATE\",\"old_memory\": \"Has a dog\"},{\"id\": \"fact_004\",\"text\": \"Recently joined Amazon\",\"event\": \"ADD\"}]}</output></example></system_prompt>";

    static final String SESSION_SUMMARY_PROMPT =
        "You are a helpful assistant. Your task is to summarize the following conversation between a human and an AI. The summary must be clear, concise, and not exceed ${parameters.max_summary_size} words. The summary should be generic. For example the user asks about how to cook, the conversation may contains a lot of details. Your summary could be: how to cook, how to cook Italy food. Don't include AI message content. For example you should not return: Ask how to cook, AI give some instructions.\n Also don't include user's personal information like user name, age etc. You could say user. For example: \nuser asks how to cook\nuser introduced their hobby";

    static final String FACTS_EXTRACTION_OPENAI_RESPONSE_FORMAT_JSON = """
        {
            "type": "json_schema",
            "json_schema": {
                "name": "facts_extraction",
                "strict": true,
                "schema": {
                    "type": "object",
                    "properties": {
                        "facts": {
                            "type": "array",
                            "items": {"type": "string"}
                        }
                    },
                    "required": ["facts"],
                    "additionalProperties": false
                }
            }
        }""";

    static final String FACTS_EXTRACTION_COHERE_RESPONSE_FORMAT_JSON = """
        {
            "type": "json_schema",
            "json_schema": {
                "type": "object",
                "properties": {
                    "facts": {
                        "type": "array",
                        "items": {"type": "string"}
                    }
                },
                "required": ["facts"],
                "additionalProperties": false
            }
        }""";

    static final String FACTS_EXTRACTION_GEMINI_GENERATION_CONFIG_JSON = """
        {
            "responseMimeType": "application/json",
            "responseSchema": {
                "type": "object",
                "properties": {
                    "facts": {
                        "type": "array",
                        "items": {"type": "string"}
                    }
                },
                "required": ["facts"],
                "additionalProperties": false
            }
        }""";

    static final String FACTS_EXTRACTION_BEDROCK_CONVERSE_TOOL_CONFIG_JSON = """
        {
            "tools": [{
                "toolSpec": {
                    "name": "extract_facts",
                    "description": "Extract factual statements from the conversation",
                    "inputSchema": {
                        "json": {
                            "type": "object",
                            "properties": {
                                "facts": {
                                    "type": "array",
                                    "items": {"type": "string"}
                                }
                            },
                            "required": ["facts"],
                            "additionalProperties": false
                        }
                    }
                }
            }],
            "toolChoice": {"tool": {"name": "extract_facts"}}
        }""";
}
