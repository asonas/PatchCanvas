import {readFileSync,writeFileSync} from "node:fs"

const html=readFileSync('dist/index.html','utf8')
const css=html.match(/<link [^>]*href="(\/assets\/[^"]+.css)"[^>]*>/)
const js=html.match(/[ \t]*<script [^>]*src="(\/assets\/[^"]+.js)"[^>]*><\/script>/)
const load=file=>readFileSync('dist'+file,'utf8')
const license=['react','react-dom','scheduler','@phosphor-icons/react'].map(name=>name+'\n'+readFileSync('node_modules/'+name+'/LICENSE','utf8')).join('\n\n')
const source=load(js[1])
if(/<\/script/i.test(source)) throw Error('Check inline script escaping')
const file=html.replace(css[0],()=>'<style>'+load(css[1])+'</style>').replace(js[0],'')
  .replace('</body>',()=>'<script type="module">'+source+'</script>\n<!--\n'+license+'\n-->\n</body>')
writeFileSync('../ui/index.html',file)
