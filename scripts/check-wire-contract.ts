// Development-only compatibility check against an existing Core checkout.
// All payloads are synthetic, parsed locally; no server writes, no tokens.
import { strict as assert } from 'node:assert';
import { randomUUID } from 'node:crypto';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
async function main() {
  const source = process.argv[2];
  if (!source) throw new Error('Pass the path of a local companion.schema.ts');
  const schema = await import(pathToFileURL(resolve(source)).href);
  const meta = {schema:'yohaku.companion.presence',schemaVersion:2,requestId:randomUUID(),deviceId:randomUUID(),sequence:1,observedAt:new Date().toISOString()};
  const media = {sessionId:randomUUID(),kind:'music',title:'Synthetic test metadata',artist:null,album:null,player:null,playback:{state:'playing',durationMs:180000,positionMs:0,sampledAt:meta.observedAt,rate:1},artwork:null,link:null};
  const payload = {meta,data:{availability:'active',lease:{ttlSeconds:60},application:null,media}};
  const parse = (v:unknown) => schema.CompanionPresenceRequestV2Schema.safeParse(v).success;
  const check = (name:string, candidate:unknown, expected:boolean) => {assert.equal(parse(candidate),expected,name);console.log('PASS '+name);};
  check('active media only',payload,true);
  check('idle with nulls',{meta,data:{availability:'idle',lease:{ttlSeconds:60},application:null,media:null}},true);
  check('active payload cannot be empty',{...payload,data:{...payload.data,media:null}},false);
  check('idle cannot publish media',{...payload,data:{...payload.data,availability:'idle'}},false);
  check('explicit unknown timings',{...payload,data:{...payload.data,media:{...media,playback:{...media.playback,durationMs:null,positionMs:null}}}},true);
  check('paused rate must be zero',{...payload,data:{...payload.data,media:{...media,playback:{...media.playback,state:'paused'}}}},false);
  check('valid paused zero rate',{...payload,data:{...payload.data,media:{...media,playback:{...media.playback,state:'paused',rate:0}}}},true);
  check('reject unsafe sequence',{...payload,meta:{...meta,sequence:Number.MAX_SAFE_INTEGER+1}},false);
  check('reject unknown raw fields',{...payload,data:{...payload.data,media:{...media,rawAudio:'invalid'}}},false);
  check('reject unknown artwork URL',{...payload,data:{...payload.data,media:{...media,artwork:{url:'http://localhost/private'}}}},false);
  check('reject missing media identity',{...payload,data:{...payload.data,media:{...media,title:null}}},false);
  for (const reason of ['paused','sleep','shutdown','privacyChanged','connectionRemoved']) {
    assert.equal(schema.CompanionPresenceClearRequestV2Schema.safeParse({meta,data:{reason}}).success,true);
    console.log('PASS clear '+reason);
  }
  assert.equal(schema.CompanionPresenceClearRequestV2Schema.safeParse({meta,data:{reason:'unknown'}}).success,false);
  console.log('PASS reject undefined clear reason');
  console.log('17 wire contract checks passed (local schema; no network writes)');
}
main().catch(e=>{console.error(e.message);process.exitCode=1;});
