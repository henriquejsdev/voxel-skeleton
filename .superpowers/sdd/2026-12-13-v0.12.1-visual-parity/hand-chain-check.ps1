# Scratch numeric check of the Java first-person EMPTY-HAND transform chain
# (anim research §8.1). Not part of the build.
$ErrorActionPreference = "Stop"

function RotY($p, $deg) { $a=$deg*[Math]::PI/180; [pscustomobject]@{x=$p.x*[Math]::Cos($a)+$p.z*[Math]::Sin($a); y=$p.y; z=-$p.x*[Math]::Sin($a)+$p.z*[Math]::Cos($a)} }
function RotX($p, $deg) { $a=$deg*[Math]::PI/180; [pscustomobject]@{x=$p.x; y=$p.y*[Math]::Cos($a)-$p.z*[Math]::Sin($a); z=$p.y*[Math]::Sin($a)+$p.z*[Math]::Cos($a)} }
function RotZ($p, $deg) { $a=$deg*[Math]::PI/180; [pscustomobject]@{x=$p.x*[Math]::Cos($a)-$p.y*[Math]::Sin($a); y=$p.x*[Math]::Sin($a)+$p.y*[Math]::Cos($a); z=$p.z} }
function T($p, $dx, $dy, $dz) { [pscustomobject]@{x=$p.x+$dx; y=$p.y+$dy; z=$p.z+$dz} }

# Arm box corners in mesh-local px (4 x 12 x 4), 1/16 scale applied last.
$fov = 70.0
$tan = [Math]::Tan($fov*[Math]::PI/360)
$aspect = 16.0/9.0
$results = @()
foreach ($cx in 0,4) { foreach ($cy in 0,12) { foreach ($cz in 0,4) {
    $p = [pscustomobject]@{x=[double]$cx; y=[double]$cy; z=[double]$cz}
    $p = T $p 5.6 0 0
    $p = RotY $p (-135)
    $p = RotX $p 200
    $p = RotZ $p 120
    $p = T $p (-1.0) 3.6 3.5
    $p = RotY $p 45
    # mesh space is 1/16
    $p = [pscustomobject]@{x=$p.x/16; y=$p.y/16; z=$p.z/16}
    $p = T $p 0.64 (-0.6) (-0.72)
    # camera: forward = -z (pose z is toward viewer), distance d = -z
    $d = -$p.z
    if ($d -le 0.01) { $results += "corner ($cx,$cy,$cz) BEHIND CAMERA z=$([Math]::Round($p.z,2))"; continue }
    $ndcX = ($p.x / ($d * $tan * $aspect))
    $ndcY = ($p.y / ($d * $tan))
    $results += ("corner ({0},{1},{2}) -> cam ({3:N2},{4:N2},{5:N2}) d={6:N2} ndc=({7:N2},{8:N2})" -f $cx,$cy,$cz,$p.x,$p.y,$p.z,$d,$ndcX,$ndcY)
} } }
$results
