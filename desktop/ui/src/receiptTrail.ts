type Event = [string,number,boolean];
type RecordView = {events:Event[]; pending:number};
export function receiptTrail(row:RecordView) {
  const events=[...(row.events ?? [])].sort((a,b)=>a[1]-b[1]);
  const has=(...kinds:string[]) => events.some(([kind])=>kinds.includes(kind));
  return {
    events,
    received:has("intent","approved"),
    started:has("launch"),
    finished:has("result","exit_ok"),
    delivered:!row.pending && events.length>0 && events.every(([, ,ack])=>ack===true),
    hubConfirmed:has("hub_confirmed"),
  };
}
