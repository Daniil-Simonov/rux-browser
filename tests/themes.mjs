import test from 'node:test';
import assert from 'node:assert/strict';
import {parseTheme} from '../ui/themes.js';

test('Theme JSON accepts only three literal RGB colors',()=>{
 const theme={accent:'#ffaa33',panel:'#141414',background:'#EEEEee'};
 assert.deepEqual(parseTheme(JSON.stringify(theme)),theme);
 for(const invalid of ['{','null','{}','[]',' '.repeat(1025),JSON.stringify({...theme,url:'https://example.org/'}),
   JSON.stringify({...theme,accent:'url(file:)'}),JSON.stringify({...theme,accent:['#111111']}),
   JSON.stringify({...theme,panel:'#abcdef;color:red'})]) assert.equal(parseTheme(invalid),null);
});
