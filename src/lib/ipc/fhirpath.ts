import { invoke } from '@tauri-apps/api/core';

/** A FHIRPath result as the panel receives it: each value as the engine
 *  writes it, compact JSON with every digit of a number (`7.30`,
 *  `12345678901234567890.5`). Read as JavaScript values, a number would be
 *  a double: 7.30 would arrive as 7.3. */
export interface FhirPathResult {
	expression: string;
	count: number;
	error: string | null;
	/** Each result, as compact JSON text. */
	shown: string[];
	/** Values captured by `trace('label')` calls, in evaluation order. */
	trace?: TraceEntry[];
}

export interface TraceEntry {
	name: string;
	count: number;
	/** The values captured, as one compact JSON array. */
	shown: string;
}

export async function evaluateFhirPath(messageId: string, expression: string): Promise<FhirPathResult> {
	return invoke('evaluate_fhirpath', { messageId, expression });
}
