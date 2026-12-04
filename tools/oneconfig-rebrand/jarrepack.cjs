const {execSync}=require('child_process');
const fs=require('fs');
const W=process.env.TEMP+'/oc9';
const JAR='C:/Users/user/.jdks/temurin-25/bin/jar.exe';
const OUT=W+'/out104';
const FINAL=W+'/OneConfig-26.3-fabric-1.10.4-remix.jar';
function jarDir(dir,target){
  fs.rmSync(target,{force:true});
  execSync('"'+JAR+'" --create --file='+target+' -C '+dir+' .',{stdio:'pipe'});
}
jarDir(W+'/int104',OUT+'/META-INF/jars/internal-1.10.4.jar');
jarDir(W+'/hud104',OUT+'/META-INF/jars/hud-1.10.4.jar');
jarDir(W+'/ui104',OUT+'/META-INF/jars/ui-1.10.4.jar');
fs.rmSync(FINAL,{force:true});
jarDir(OUT,FINAL);
console.log('repacked with jar tool');
