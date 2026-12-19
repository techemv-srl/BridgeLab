// Which segment type the Segment Grid shows, when the tree asks for one
// ("Show all OBX in a table") and when the message changes.

import { defaultGridSegment, type SegmentCount } from '#lib/ipc/parser.ts';

/**
 * The grid loads the segment counts of a message only while it is in front:
 * behind another bottom panel they stay those of the message it last
 * showed. A request from the tree that comes before the counts of the
 * message now open are in (the tabs were switched, or the text edited,
 * while the grid was behind; or they are still loading) is kept, and
 * shown once they are. Checked against the counts of the message before,
 * it was lost whenever that one had no such segment, and the grid stayed
 * on the segment it showed before.
 */
export class GridSegmentChoice {
	/** The message the loaded counts are of. */
	private countsOf: string | null = null;
	private counts: SegmentCount[] = [];
	/** A request waiting for the counts of the message open now. */
	private pending: string | null = null;

	/** The tree asks for `segment` while `messageId` is open: the segment
	 *  to show now, or null when there is nothing to change yet (the
	 *  request then waits for the counts, see `loaded`). */
	request(segment: string, messageId: string): string | null {
		if (this.countsOf !== messageId) {
			this.pending = segment;
			return null;
		}
		this.pending = null;
		return this.counts.some((c) => c.segment_type === segment) ? segment : null;
	}

	/** The counts of `messageId` are in: the segment to show. The one the
	 *  tree asked for while they loaded comes first, then `shown` (the one
	 *  shown before, kept when this message has it too). */
	loaded(messageId: string, counts: SegmentCount[], shown: string | null | undefined): string | null {
		this.countsOf = messageId;
		this.counts = counts;
		const wanted = this.pending ?? shown;
		this.pending = null;
		return defaultGridSegment(counts, wanted);
	}
}
