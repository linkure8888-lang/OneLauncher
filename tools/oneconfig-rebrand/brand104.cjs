// Rebrand OneConfig 1.10.4 -> Remix Companion (same recipe as the 1.9.4 run):
// outer metadata + inner jars' user-visible assets/lang; bytecode names stay.
const fs=require('fs'), path=require('path');
const {execSync}=require('child_process');
const W=process.env.TEMP+'/oc9';
const SRC=W+'/src104';
const OUT=W+'/out104';
const ICON='C:/Users/user/Desktop/OneClient/packages/oneclient_app/icons/512x512.png';
const COMPANION_ICON='C:/Users/user/Desktop/OneClient/companion/src/main/resources/assets/remix_companion/icon.png';
fs.rmSync(OUT,{recursive:true,force:true});
fs.mkdirSync(OUT,{recursive:true});
fs.cpSync(SRC,OUT,{recursive:true});

// 1. outer fabric.mod.json: name/authors/contact/icon; id stays 'oneconfig' (mods depend on it)
const fmjP=OUT+'/fabric.mod.json';
const fmj=JSON.parse(fs.readFileSync(fmjP,'utf8'));
fmj.name='Remix Companion';
fmj.authors=['Remix'];
if(fmj.contact) fmj.contact={homepage:'https://github.com/linkure8888-lang/OneLauncher'};
fmj.icon='oneconfig-icon.png';
fs.writeFileSync(fmjP,JSON.stringify(fmj,null,2));

// 2. outer icon
fs.copyFileSync(COMPANION_ICON,OUT+'/oneconfig-icon.png');

// 3. outer lang: user-visible strings
function brandLang(p){
  let s=fs.readFileSync(p,'utf8');
  s=s.split('OneConfig').join('Remix Companion');
  s=s.split('polyfrost.org/legal').join('github.com/linkure8888-lang/OneLauncher');
  s=s.split('discord.gg/polyfrost').join('t.me/remixclient_ru');
  s=s.split('polyfrost.org').join('github.com/linkure8888-lang/OneLauncher');
  s=s.split('Polyfrost').join('Remix');
  fs.writeFileSync(p,s);
}
brandLang(OUT+'/assets/oneconfig/lang/en_us.json');

// 4. inner jars: internal jar carries CHANGELOG, brand png, main lang
function rezip(dir,out){
  execSync('cd /d "'+dir+'" && powershell -NoProfile -Command "Compress-Archive -Path * -DestinationPath \''+out+'\' -Force"');
}
const INT=OUT+'/META-INF/jars/internal-1.10.4.jar';
const INTDIR=W+'/int104';
fs.rmSync(INTDIR,{recursive:true,force:true});
fs.mkdirSync(INTDIR,{recursive:true});
execSync('cd /d "'+W+'" && unzip -oq "'+INT+'" -d int104');
// changelog -> neutral text
fs.writeFileSync(INTDIR+'/assets/oneconfig/CHANGELOG.md',
  '# Remix Companion\n\nRemix Client companion library. See https://github.com/linkure8888-lang/OneLauncher\n');
// brand png -> remix icon
fs.copyFileSync(COMPANION_ICON,INTDIR+'/assets/oneconfig/brand/polyfrost.png');
// main lang
brandLang(INTDIR+'/assets/oneconfig/en_default.lang');
const hudLang=INTDIR; // hud lang lives in hud jar
execSync('cd /d "'+W+'" && unzip -oq "'+OUT+'/META-INF/jars/hud-1.10.4.jar" -d hud104');
brandLang(W+'/hud104/assets/oneconfig/hud/en_default.lang');
// ui jar lang files
execSync('cd /d "'+W+'" && unzip -oq "'+OUT+'/META-INF/jars/ui-1.10.4.jar" -d ui104');
brandLang(W+'/ui104/en_default.lang');
if(fs.existsSync(W+'/ui104/assets/oneconfig/lang/en_us.json')) brandLang(W+'/ui104/assets/oneconfig/lang/en_us.json');
// textures: pause menu -> remix icon
if(fs.existsSync(OUT+'/assets/oneconfig/textures/gui/sprites/pause_menu.png'))
  fs.copyFileSync(ICON,OUT+'/assets/oneconfig/textures/gui/sprites/pause_menu.png');

// 5. rezip inner jars (store, no compression surprises)
function jarDir(dir,target){
  fs.rmSync(target,{force:true});
  execSync('cd /d "'+dir+'" && powershell -NoProfile -Command "$files = Get-ChildItem -Recurse -File | ForEach-Object { $_.FullName.Substring((Get-Location).Path.Length+1) }; Compress-Archive -Path * -DestinationPath \''+target+'\' -Force"');
}
jarDir(W+'/int104',INT);
jarDir(W+'/hud104',OUT+'/META-INF/jars/hud-1.10.4.jar');
jarDir(W+'/ui104',OUT+'/META-INF/jars/ui-1.10.4.jar');
console.log('branded');
