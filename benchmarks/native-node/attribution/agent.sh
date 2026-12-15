set -eo pipefail
mkdir -p agent32 boot32
exports=""
javac -proc:none -d boot32 Meter.java
javac -proc:none $exports -cp "boot32:modules/lang-painless/*" -d agent32 Agent.java
printf 'Premain-Class: attribution.Agent\nClass-Path: modules/lang-painless/asm-9.10.1.jar\n  modules/lang-painless/asm-commons-9.10.1.jar\n  modules/lang-painless/asm-tree-9.10.1.jar\n' > manifest32
jar cf boot32.jar -C boot32 .
jar cfm agent32.jar manifest32 -C agent32 .
echo "$exports -Xbootclasspath/a:$PWD/boot32.jar -javaagent:$PWD/agent32.jar" >opts32
java $exports -Xbootclasspath/a:$PWD/boot32.jar -javaagent:$PWD/agent32.jar -version