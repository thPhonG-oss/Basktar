class DCLogic{constructor(){this.props={};this.setState=u=>{Object.assign(this.state,typeof u=="function"?u(this.state):u);this.draw()}}}
function mount(host,tpl,C,props){const c=new C();c.props=props;const get=(p,s)=>p=="true"?true:p=="false"?false:p.split(".").reduce((o,k)=>o==null?o:o[k],s);
const H=/\{\{\s*([\w.$]+)\s*\}\}/g;const NS="http://www.w3.org/2000/svg";const rep=(t,s)=>t.replace(H,(m,p)=>{const v=get(p,s);if(v===undefined)console.error(host.id+" missing hole "+p);return v});
const walk=(n,s,out)=>{if(n.nodeType==3){out.append(rep(n.data,s));return}if(n.nodeType!=1)return;const t=n.localName;const val=a=>get(n.getAttribute(a).replace(H,"$1").trim(),s);
if(t=="sc-if"){if(val("value"))n.childNodes.forEach(k=>walk(k,s,out));return}if(t=="sc-for"){val("list").forEach((x,i)=>n.childNodes.forEach(k=>walk(k,{...s,$index:i,[n.getAttribute("as")]:x},out)));return}
const e=n.cloneNode(false);for(const a of [...n.attributes]){if(a.name=='ref'){e.removeAttribute('ref');continue}if(/^on[a-z]+$/.test(a.name)){e.removeAttribute(a.name);const f=get(a.value.replace(H,"$1").trim(),s);if(!f)console.error("no handler "+a.value);const ev=a.name=="onchange"?"oninput":a.name=="ondoubleclick"?"ondblclick":a.name;e[ev]=f}else e.setAttribute(a.name,rep(a.value,s))}n.childNodes.forEach(k=>walk(k,s,e));out.append(e)};
c.draw=()=>{const f=document.createDocumentFragment(),s=c.renderVals();tpl.childNodes.forEach(k=>walk(k,s,f));host.replaceChildren(f)};c.draw();return c}
window.B={};
