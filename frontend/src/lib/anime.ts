// The club follows the UTC+8 broadcast date, including for members abroad.
export function broadcastDay(date = new Date()) {
	return new Date(date.getTime() + 8 * 3600_000).getUTCDay() || 7;
}
